use crate::types::{GenericId, Type};

pub(super) struct ValueUse {
    generic: GenericId,
}

impl ValueUse {
    pub(super) fn of(generic: GenericId) -> Self {
        Self { generic }
    }

    pub(super) fn is_in(&self, signature: &Type) -> bool {
        match signature {
            Type::Generic(found) => *found == self.generic,
            Type::Ref(_, inner) | Type::Mut(_, inner) => {
                !matches!(**inner, Type::Generic(_)) && self.is_in(inner)
            }
            Type::Named(_, parts) => parts.iter().any(|part| self.is_in(part)),
            Type::Function(_, parameters, result) => parameters
                .iter()
                .chain(std::iter::once(result.as_ref()))
                .any(|part| self.is_in(part)),
            Type::Var(_) | Type::Primitive(_) | Type::TraitObject(_) => false,
        }
    }
}
