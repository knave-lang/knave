use crate::core::BindingId;
use crate::types::assumed_collections::CollectionAssumption;
use crate::types::pinning::LiteralDefault;

pub(in crate::types) trait CalleeParameterFacts {
    fn written_at(&self, function: BindingId, position: usize) -> bool;
    fn written_parameter_count(&self, function: BindingId) -> usize;
    fn literal_default(&self, function: BindingId, position: usize) -> Option<&LiteralDefault>;
    fn assumed_collection(
        &self,
        function: BindingId,
        position: usize,
    ) -> Option<CollectionAssumption>;
}
