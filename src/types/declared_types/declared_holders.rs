use super::declared_parts::DeclaredParts;
use super::enum_cases::EnumCases;
use crate::core::{BindingArena, BindingId, FieldLabel, FieldSpelling, PairPosition};
use crate::types::declarations::TypeDeclarations;
use crate::types::ty::Type;
use crate::types::typed::TypedArgument;
use crate::types::view_coercion::ViewCoercion;

#[derive(Clone, Copy)]
pub struct DeclaredHolders<'a> {
    types: &'a TypeDeclarations,
    cases: EnumCases<'a>,
}

impl<'a> DeclaredHolders<'a> {
    pub fn new(types: &'a TypeDeclarations, bindings: &'a BindingArena) -> Self {
        Self {
            types,
            cases: EnumCases::new(types, bindings),
        }
    }

    pub fn payloads(&self, variant: BindingId) -> Option<DeclaredParts<'a>> {
        let owner = self.cases.owner_of(variant)?;
        let (definition, case) = self.cases.case(variant)?;
        let payloads = case.payload_types();
        Some(DeclaredParts::new(owner, &definition.params, payloads))
    }

    pub fn fields(&self, structure: BindingId) -> Option<DeclaredParts<'a>> {
        let definition = self.types.structs().get(structure)?;
        let fields = definition.fields.iter().map(|(_, field)| field).collect();
        Some(DeclaredParts::new(structure, &definition.params, fields))
    }

    pub fn field(&self, owner: BindingId, label: &FieldLabel) -> Option<DeclaredParts<'a>> {
        if let FieldSpelling::Pair(position) = label.spelling {
            return self.pair_part(owner, position);
        }
        let definition = self.types.structs().get(owner)?;
        let field = definition.field(&label.name)?;
        Some(DeclaredParts::new(owner, &definition.params, vec![field]))
    }

    pub fn adds_box(&self, payload: &Type, argument: &Type) -> bool {
        self.types.is_box(payload) && !self.types.is_box(argument)
    }

    pub fn borrows_as_slice(&self, parameter: &Type, argument: &TypedArgument) -> bool {
        let coercion = ViewCoercion::new(parameter.referent(), &argument.value.ty);
        argument.lends_its_value() && coercion.viewed_items(self.types.rust_types()).is_some()
    }

    fn pair_part(&self, pair: BindingId, position: PairPosition) -> Option<DeclaredParts<'a>> {
        let definition = self.cases.enumeration(pair)?;
        let parts = definition.variants.first()?.payload_types();
        let part = parts.get(position.index()).copied()?;
        Some(DeclaredParts::new(pair, &definition.params, vec![part]))
    }
}
