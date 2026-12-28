use super::Instance;
use crate::types::function_uses::NamedUse;

pub(super) struct PassedInstance {
    pub(super) instance: Instance,
    pub(super) passed_by: NamedUse,
}
