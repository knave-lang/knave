use crate::core::BindingId;
use crate::types::collection_assumption::CollectionAssumption;
use crate::types::literal_defaults::LiteralDefault;
use crate::types::ty::Type;

pub(in crate::types) trait CalleeParameterFacts {
    fn written_at(&self, function: BindingId, position: usize) -> bool;
    fn lent_to<'t>(&self, function: BindingId, lent: &'t Type) -> &'t Type;
    fn written_parameter_count(&self, function: BindingId) -> usize;
    fn literal_default(&self, function: BindingId, position: usize) -> Option<&LiteralDefault>;
    fn assumed_collection(
        &self,
        function: BindingId,
        position: usize,
    ) -> Option<CollectionAssumption>;
}
