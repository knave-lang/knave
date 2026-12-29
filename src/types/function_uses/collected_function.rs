use super::collected_use::CollectedUse;
use crate::core::BindingId;
use crate::types::instantiation_target::InstantiationTarget;

pub(in crate::types) struct CollectedFunction<'c> {
    pub(in crate::types) function: BindingId,
    pub(in crate::types) target: &'c InstantiationTarget,
    pub(in crate::types) uses: &'c [CollectedUse<'c>],
}
