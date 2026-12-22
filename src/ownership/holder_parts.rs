use super::held_closure_kinds::HeldClosureKinds;
use super::held_type_arguments::HeldTypeArguments;
use crate::core::{
    BindingArena, BindingId, BindingKind, FieldLabel, FieldSpelling, PairPosition, VariantInfo,
};
use crate::types::{
    GenericParam, Type, TypeDeclarations, TypedBinder, TypedPattern, TypedPatternKind,
};

struct DeclaredParts<'a> {
    parameters: &'a [GenericParam],
    types: Vec<&'a Type>,
}

#[derive(Clone, Copy)]
pub(super) struct HolderParts<'a> {
    types: &'a TypeDeclarations,
    bindings: &'a BindingArena,
}

impl<'a> HolderParts<'a> {
    pub(super) fn new(types: &'a TypeDeclarations, bindings: &'a BindingArena) -> Self {
        Self { types, bindings }
    }

    pub(super) fn raise_from_payloads(
        &self,
        holder: &mut Type,
        variant: BindingId,
        payloads: &[Type],
    ) {
        if let Some(declared) = self.payloads(variant) {
            Self::raise_from_parts(holder, &declared, payloads);
        }
    }

    pub(super) fn raise_from_field(&self, holder: &mut Type, label: &FieldLabel, value: &Type) {
        if let Some(declared) = self.field(holder, label) {
            Self::raise_from_parts(holder, &declared, std::slice::from_ref(value));
        }
    }

    fn raise_from_parts(holder: &mut Type, declared: &DeclaredParts<'_>, used: &[Type]) {
        let mut arguments = HeldTypeArguments::default();
        for (declared, used) in declared.types.iter().zip(used) {
            arguments.bind(declared, used);
        }
        let Type::Named(name, _) = holder else {
            return;
        };
        let parameters = declared.parameters.iter().map(|param| param.id);
        let declared_holder = Type::Named(*name, parameters.map(Type::Generic).collect());
        arguments.raise_in(holder, &declared_holder);
    }

    pub(super) fn field_type(&self, holder: &Type, label: &FieldLabel) -> Option<Type> {
        let declared = self.field(holder, label)?;
        Self::held_parts(&declared, holder).pop()
    }

    pub(super) fn bound_by<'p>(
        &self,
        pattern: &'p TypedPattern,
        holder: &Type,
    ) -> Vec<(&'p TypedBinder, Type)> {
        if !holder.holds_function() {
            return Vec::new();
        }
        let (declared, patterns) = match &pattern.kind {
            TypedPatternKind::Bind(binder) => return vec![(binder, holder.clone())],
            TypedPatternKind::Variant(variant, parts) => (self.payloads(*variant), parts),
            TypedPatternKind::Struct(structure, parts) => (self.fields(*structure), parts),
            TypedPatternKind::Wildcard | TypedPatternKind::Literal(..) => return Vec::new(),
        };
        let held = declared.map_or_else(Vec::new, |declared| Self::held_parts(&declared, holder));
        (patterns.iter().zip(&held))
            .flat_map(|(pattern, part)| self.bound_by(pattern, part))
            .collect()
    }

    fn held_parts(declared: &DeclaredParts<'_>, holder: &Type) -> Vec<Type> {
        let Type::Named(_, arguments) = holder.referent() else {
            return Vec::new();
        };
        let replacements = (declared.parameters.iter().map(|param| param.id))
            .zip(arguments.iter().cloned())
            .collect();
        (declared.types.iter())
            .map(|part| HeldClosureKinds::all_fn(part).substitute(&replacements))
            .collect()
    }

    fn field(&self, holder: &Type, label: &FieldLabel) -> Option<DeclaredParts<'a>> {
        let Type::Named(owner, _) = holder.referent() else {
            return None;
        };
        if let FieldSpelling::Pair(position) = label.spelling {
            return self.pair_part(*owner, position);
        }
        let definition = self.types.structs().get(*owner)?;
        Some(DeclaredParts {
            parameters: &definition.params,
            types: vec![definition.field(&label.name)?],
        })
    }

    fn pair_part(&self, pair: BindingId, position: PairPosition) -> Option<DeclaredParts<'a>> {
        let definition = self.types.enums().get(pair)?;
        let parts = definition.variants.first()?.payload_types();
        Some(DeclaredParts {
            parameters: &definition.params,
            types: vec![parts.get(position.index()).copied()?],
        })
    }

    fn fields(&self, structure: BindingId) -> Option<DeclaredParts<'a>> {
        let definition = self.types.structs().get(structure)?;
        Some(DeclaredParts {
            parameters: &definition.params,
            types: definition.fields.iter().map(|(_, field)| field).collect(),
        })
    }

    fn payloads(&self, variant: BindingId) -> Option<DeclaredParts<'a>> {
        let BindingKind::Variant(_, VariantInfo { owner, index, .. }) =
            self.bindings.get(variant).kind()
        else {
            return None;
        };
        let definition = self.types.enums().get(owner)?;
        Some(DeclaredParts {
            parameters: &definition.params,
            types: definition.variants.get(index)?.payload_types(),
        })
    }
}
