use super::call_ties::CallTies;
use super::kept_by_result::KeptByResult;
use super::result_ties::ResultTies;
use super::unproven_flows::UnprovenFlows;
use crate::types::{PassedCall, TemplateTies, TypedExpr, TypedProgram};

pub struct CautiousTies<'p> {
    proven: ResultTies<'p>,
    unproven: UnprovenFlows<'p>,
}

impl<'p> CautiousTies<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            proven: ResultTies::new(program),
            unproven: UnprovenFlows::new(program),
        }
    }
}

impl CallTies for CautiousTies<'_> {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies> {
        self.proven.of(call)
    }

    fn kept_by_the_result_of(&self, callee: &TypedExpr) -> KeptByResult {
        self.proven.kept_by_the_result_of(callee)
    }

    fn unproven_flows(&self) -> Option<&UnprovenFlows<'_>> {
        Some(&self.unproven)
    }
}
