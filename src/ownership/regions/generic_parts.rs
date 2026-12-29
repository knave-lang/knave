use super::place_path::PlacePath;
use crate::types::{GenericId, GenericParam, Type, TypeDeclarations};

pub(super) struct GenericParts<'t> {
    types: &'t TypeDeclarations,
}

impl<'t> GenericParts<'t> {
    pub(super) fn new(types: &'t TypeDeclarations) -> Self {
        Self { types }
    }

    pub(super) fn that_make_up(&self, holder: &Type) -> Option<Vec<(GenericId, PlacePath)>> {
        match holder {
            Type::Generic(generic) => Some(vec![(*generic, PlacePath::default())]),
            Type::Named(_, arguments) => (arguments.iter().enumerate())
                .map(|(position, argument)| match argument {
                    Type::Generic(generic) => {
                        Some((*generic, self.path_of_argument(holder, position)?))
                    }
                    _ => None,
                })
                .collect(),
            _ => None,
        }
    }

    fn path_of_argument(&self, holder: &Type, position: usize) -> Option<PlacePath> {
        let Type::Named(binding, _) = holder else {
            return None;
        };
        if let Some(definition) = self.types.structs().get(*binding) {
            let sought = Self::parameter_at(&definition.params, position)?;
            return (definition.fields.iter())
                .find(|(_, field)| *field == sought)
                .map(|(name, _)| PlacePath::of_field(name));
        }
        let definition = self.types.enums().get(*binding)?;
        let sought = Self::parameter_at(&definition.params, position)?;
        (definition.variants.iter().enumerate()).find_map(|(variant, declared)| {
            let mut payloads = declared.payload_types().into_iter();
            let payload = payloads.position(|payload| *payload == sought)?;
            Some(PlacePath::of_payload(variant, payload))
        })
    }

    fn parameter_at(parameters: &[GenericParam], position: usize) -> Option<Type> {
        parameters
            .get(position)
            .map(|parameter| Type::Generic(parameter.id))
    }
}
