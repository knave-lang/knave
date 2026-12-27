use crate::core::BindingId;
use crate::ownership::call_ties::CallTies;
use crate::ownership::result_ties::ResultTies;
use crate::types::{PassedCall, TemplateTies, TypedExpr, TypedProgram};

pub struct EveryTie<'p> {
    results: ResultTies<'p>,
}

impl<'p> EveryTie<'p> {
    pub fn in_program(program: &'p TypedProgram) -> Self {
        Self {
            results: ResultTies::new(program),
        }
    }
}

impl CallTies for EveryTie<'_> {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies> {
        let ties = self.results.of(call.callee).unwrap_or_default();
        let captured = self.results.opaque_result_captures(call.callee);
        Some(ties | TemplateTies::new(&captured, &[]))
    }

    fn closures_traced_through(&self, _callee: &TypedExpr) -> Vec<BindingId> {
        Vec::new()
    }
}
