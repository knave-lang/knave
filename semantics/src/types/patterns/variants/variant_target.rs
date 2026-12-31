use crate::core::{BindingId, VariantInfo};
use crate::types::Type;

pub(in crate::types) struct VariantTarget {
    pub(in crate::types) binding: BindingId,
    pub(in crate::types) info: VariantInfo,
    pub(in crate::types) arguments: Vec<Type>,
}

impl VariantTarget {
    pub(in crate::types) fn new(
        binding: BindingId,
        info: VariantInfo,
        arguments: Vec<Type>,
    ) -> Self {
        Self {
            binding,
            info,
            arguments,
        }
    }
}
