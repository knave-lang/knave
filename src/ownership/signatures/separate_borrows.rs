use crate::types::{Lifetime, SingleInstantiations, Type};

pub struct SeparateBorrows<'p> {
    instantiations: &'p SingleInstantiations,
}

impl<'p> SeparateBorrows<'p> {
    pub fn new(instantiations: &'p SingleInstantiations) -> Self {
        Self { instantiations }
    }

    pub fn exist_in(&self, signature: &Type) -> bool {
        match signature {
            Type::Generic(generic) => self.instantiations.type_of(*generic).is_none(),
            Type::Ref(Lifetime::Written(_), _) | Type::Mut(Lifetime::Written(_), _) => true,
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.exist_in(inner),
            Type::Named(_, arguments) => self.exist_in_any(arguments),
            Type::Function(_, parameters, result) => {
                self.exist_in_any(parameters) || self.exist_in(result)
            }
            Type::Primitive(_) | Type::TraitObject(_) | Type::Var(_) => false,
        }
    }

    fn exist_in_any(&self, types: &[Type]) -> bool {
        types.iter().any(|ty| self.exist_in(ty))
    }
}
