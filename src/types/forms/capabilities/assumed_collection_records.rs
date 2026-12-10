use crate::types::assumed_collections::CollectionAssumption;
use crate::types::typed::TypedExpr;

pub(in crate::types) trait AssumedCollectionRecords {
    fn record_assumption(&mut self, target: &TypedExpr, assumption: CollectionAssumption);
}
