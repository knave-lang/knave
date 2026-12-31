use crate::types::collections::CollectionAssumption;
use crate::types::typed::TypedExpr;

pub(in crate::types) trait CollectionAssumptions {
    fn assume_unknown_collection(&mut self, target: &TypedExpr, assumption: CollectionAssumption);
}
