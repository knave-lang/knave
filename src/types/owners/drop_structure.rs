use crate::core::{BindingId, RustDrop};
use crate::types::{CopyRules, Declarations, Destructors, EnumDefinition, Type, TypedProgram};

pub struct DropStructure<'p> {
    declarations: &'p Declarations,
    copy: CopyRules<'p>,
    dropping_traits: Vec<BindingId>,
}

impl<'p> DropStructure<'p> {
    const LARGEST_JUDGED_TYPE: usize = 256;

    pub fn new(program: &'p TypedProgram) -> Self {
        let declarations = &program.declarations;
        Self {
            declarations,
            copy: CopyRules::new(declarations, &program.generics),
            dropping_traits: Destructors::new(declarations.traits()).implemented_traits(),
        }
    }

    pub fn is_copy(&self, ty: &Type) -> bool {
        self.copy.is_copy(ty)
    }

    pub fn is_judged(ty: &Type) -> bool {
        Self::node_count(ty) <= Self::LARGEST_JUDGED_TYPE
    }

    fn node_count(ty: &Type) -> usize {
        1 + ty.parts().into_iter().map(Self::node_count).sum::<usize>()
    }

    pub fn has_destructor(&self, ty: &Type) -> bool {
        let traits = self.declarations.traits().table();
        self.dropping_traits
            .iter()
            .any(|dropping| traits.rows(*dropping).fits_subject(ty))
    }

    pub fn is_opaque(&self, ty: &Type) -> bool {
        let rust_types = self.declarations.types().rust_types();
        matches!(ty, Type::Named(binding, _) if rust_types.is_opaque(*binding))
    }

    pub fn dropped_parts(&self, ty: &Type) -> Option<Vec<Type>> {
        if self.rust_drop(ty) == Some(RustDrop::Unstated) {
            return None;
        }
        self.held_parts(ty)
    }

    fn rust_drop(&self, ty: &Type) -> Option<RustDrop> {
        let Type::Named(binding, _) = ty else {
            return None;
        };
        let rust_type = self.declarations.types().rust_types().get(*binding)?;
        Some(rust_type.drop)
    }

    pub fn held_parts(&self, ty: &Type) -> Option<Vec<Type>> {
        let Type::Named(binding, arguments) = ty else {
            return None;
        };
        let types = self.declarations.types();
        if let Some(definition) = types.structs().get(*binding) {
            let fields = definition.instantiated_fields(arguments).into_iter();
            return Some(fields.map(|(_, field)| field).collect());
        }
        match types.enums().get(*binding) {
            Some(definition) => Self::payload_types(definition, arguments),
            None => types.rust_types().get(*binding).map(|_| arguments.clone()),
        }
    }

    fn payload_types(definition: &EnumDefinition, arguments: &[Type]) -> Option<Vec<Type>> {
        let payloads: Option<Vec<Vec<Type>>> = (0..definition.variants.len())
            .map(|variant| definition.instantiated_payload(variant, arguments))
            .collect();
        payloads.map(|payloads| payloads.concat())
    }
}
