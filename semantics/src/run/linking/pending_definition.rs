use super::call_sites::CallSites;
use super::global::Global;
use crate::types::TypedDefinition;

pub struct PendingDefinition<'p> {
    pub definition: &'p TypedDefinition,
    pub global: Global,
    pub sites: CallSites,
}
