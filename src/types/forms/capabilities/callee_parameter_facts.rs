use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::types::collection_assumption::CollectionAssumption;
use crate::types::literal_default::LiteralDefault;

pub(in crate::types) trait CalleeParameterFacts {
    fn written_at(&self, function: BindingId, position: usize) -> bool;
    fn written_parameter_count(&self, function: BindingId) -> usize;
    fn literal_default(&self, function: BindingId, position: usize) -> Option<&LiteralDefault>;
    fn without_result_explanation(&self, function: BindingId, diagnostic: Diagnostic)
    -> Diagnostic;
    fn assumed_collection(
        &self,
        function: BindingId,
        position: usize,
    ) -> Option<CollectionAssumption>;
}
