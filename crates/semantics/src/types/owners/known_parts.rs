use crate::core::{BindingId, RustDrop};
use crate::types::{Declarations, EnumDefinition, Type};

#[derive(Clone, Copy)]
pub struct KnownParts<'p> {
    declarations: &'p Declarations,
}

impl<'p> KnownParts<'p> {
    const LARGEST_OPENED_TYPE: usize = 256;

    pub fn new(declarations: &'p Declarations) -> Self {
        Self { declarations }
    }

    pub fn of(&self, ty: &Type) -> Option<Vec<Type>> {
        match ty {
            Type::Primitive(_) | Type::Generic(_) => Some(Vec::new()),
            Type::Function(..) | Type::TraitObject(_) | Type::Var(_) => None,
            Type::Ref(_, value) | Type::Mut(_, value) => Some(vec![value.as_ref().clone()]),
            Type::Named(binding, arguments) => (Self::node_count(ty) <= Self::LARGEST_OPENED_TYPE)
                .then(|| self.held_by(*binding, arguments))
                .flatten(),
        }
    }

    fn node_count(ty: &Type) -> usize {
        1 + ty.parts().into_iter().map(Self::node_count).sum::<usize>()
    }

    fn held_by(&self, binding: BindingId, arguments: &[Type]) -> Option<Vec<Type>> {
        let types = self.declarations.types();
        if let Some(definition) = types.structs().get(binding) {
            let fields = definition.instantiated_fields(arguments).into_iter();
            return Some(fields.map(|(_, field)| field).collect());
        }
        let rust_type = types.rust_types().get(binding);
        if rust_type.is_some_and(|rust_type| rust_type.drop == RustDrop::Unstated) {
            return None;
        }
        match types.enums().get(binding) {
            Some(definition) => Self::payload_types(definition, arguments),
            None => rust_type.map(|_| arguments.to_vec()),
        }
    }

    fn payload_types(definition: &EnumDefinition, arguments: &[Type]) -> Option<Vec<Type>> {
        let payloads: Option<Vec<Vec<Type>>> = (0..definition.variants.len())
            .map(|variant| definition.instantiated_payload(variant, arguments))
            .collect();
        payloads.map(|payloads| payloads.concat())
    }
}
