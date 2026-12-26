use crate::core::BindingId;
use crate::ownership::call_ties::CallTies;
use crate::ownership::result_ties::ResultTies;
use crate::types::{PassedCall, TemplateTies, TypedExpr};

pub struct EveryTie<'t, 'p> {
    results: &'t ResultTies<'p>,
}

impl<'t, 'p> EveryTie<'t, 'p> {
    pub fn new(results: &'t ResultTies<'p>) -> Self {
        Self { results }
    }
}

impl CallTies for EveryTie<'_, '_> {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies> {
        let ties = self.results.of(call.callee).unwrap_or_default();
        let captured = self.results.opaque_result_captures(call.callee);
        Some(ties | TemplateTies::new(&captured, &[]))
    }

    fn closures_traced_through(&self, _callee: &TypedExpr) -> Vec<BindingId> {
        Vec::new()
    }
}
