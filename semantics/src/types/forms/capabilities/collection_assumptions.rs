use crate::types::collection_assumption::CollectionAssumption;
use crate::types::typed::TypedExpr;

pub(in crate::types) trait CollectionAssumptions {
    fn assume_unknown_collection(&mut self, target: &TypedExpr, assumption: CollectionAssumption);
}
