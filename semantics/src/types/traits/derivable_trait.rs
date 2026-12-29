use super::derived_trait::DerivedTrait;
use crate::core::BindingId;

#[derive(Clone, Copy)]
pub(in crate::types) struct DerivableTrait {
    pub(in crate::types) binding: BindingId,
    pub(in crate::types) derived: DerivedTrait,
}
