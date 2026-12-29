use crate::core::BindingId;
use crate::types::ty::Bound;

pub(in crate::types) trait TraitRequirements {
    fn brings_back(&self, required: &Bound, declared: BindingId) -> bool;
}
