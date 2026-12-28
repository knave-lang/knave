mod coerced_value;

pub use coerced_value::CoercedValue;

use super::kept_by_result::KeptByResult;
use crate::types::{PassedCall, TemplateTies, TypedExpr};

pub trait CallTies {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies>;

    fn kept_by_the_result_of(&self, callee: &TypedExpr) -> KeptByResult;

    fn may_return_from(&self, _call: PassedCall<'_>) -> bool {
        true
    }

    fn coerced_by<'e>(&self, _call: PassedCall<'e>) -> Vec<CoercedValue<'e>> {
        Vec::new()
    }
}
