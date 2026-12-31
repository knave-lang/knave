use super::Instance;
use crate::types::instantiation::StructPassage;

pub(super) struct PassedInstance {
    pub(super) instance: Instance,
    pub(super) passed_by: StructPassage,
}
