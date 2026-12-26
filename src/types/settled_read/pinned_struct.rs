use crate::core::BindingId;
use crate::types::ty::Type;

#[derive(Clone, Copy, Debug)]
pub(in crate::types) struct PinnedStruct {
    binding: BindingId,
    references: usize,
}

impl PinnedStruct {
    pub(in crate::types) fn new(binding: BindingId, references: usize) -> Self {
        Self {
            binding,
            references,
        }
    }

    pub(in crate::types) fn by_value(binding: BindingId) -> Self {
        Self::new(binding, 0)
    }

    pub(in crate::types) fn binding(&self) -> BindingId {
        self.binding
    }

    pub(in crate::types) fn owner_type(&self, arguments: Vec<Type>) -> Type {
        let named = Type::Named(self.binding, arguments);
        (0..self.references).fold(named, |inner, _| Type::shared(inner))
    }
}
