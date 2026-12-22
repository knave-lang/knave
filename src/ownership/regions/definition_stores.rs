use super::stored_arguments::Store;
use crate::types::{StoredFlows, TypedLambda};

#[derive(Default)]
pub struct DefinitionStores {
    pub flows: StoredFlows,
    pub(super) positions: Vec<Store>,
}

impl DefinitionStores {
    pub(super) fn new(flows: StoredFlows, lambda: &TypedLambda) -> Self {
        let positions = Store::between(&flows, lambda);
        Self { flows, positions }
    }
}
