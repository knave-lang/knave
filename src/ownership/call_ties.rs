use super::kept_by_result::KeptByResult;
use super::regions::Store;
use crate::types::{PassedCall, TemplateTies, Type, TypedExpr};

pub trait CallTies {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies>;

    fn kept_by_the_result_of(&self, callee: &TypedExpr) -> KeptByResult;

    fn declared(&self, _callee: &TypedExpr) -> Option<&Type> {
        None
    }

    fn shares_one_lifetime(&self, _callee: &TypedExpr) -> bool {
        false
    }

    fn stores(&self, _callee: &TypedExpr) -> Vec<Store> {
        Vec::new()
    }

    fn reborrows(&self, _callee: &TypedExpr, _position: usize) -> bool {
        true
    }

    fn reads_a_field(&self, _callee: &TypedExpr) -> bool {
        false
    }
}
