use super::ExpectedPlaces;
use super::declared_call::DeclaredCall;
use crate::core::PassedArguments;
use crate::emit::function_casts::expectation::Expectation;
use crate::emit::plan::EmitPlan;
use crate::emit::shared_functions::Signatures;
use crate::types::{PassedCall, TypedExpr, TypedProgram};

pub(in crate::emit::function_casts) struct CallPlaces<'a> {
    program: &'a TypedProgram,
    signatures: Signatures<'a>,
}

impl<'a> CallPlaces<'a> {
    pub(in crate::emit::function_casts) fn new(
        program: &'a TypedProgram,
        plan: &'a EmitPlan<'a>,
    ) -> Self {
        Self {
            program,
            signatures: Signatures::new(program, plan),
        }
    }

    pub(in crate::emit::function_casts) fn expected_by(
        &self,
        call: PassedCall<'_>,
        position: usize,
        of_result: &ExpectedPlaces,
    ) -> ExpectedPlaces {
        let declared = (self.signatures.of(call.callee))
            .and_then(|signature| DeclaredCall::of(signature, call.arguments));
        match declared {
            Some(declared) if !declared.joins(position, of_result) => {
                self.expected_alone(&declared, call, position)
            }
            _ => ExpectedPlaces::from(Expectation::Fixed),
        }
    }

    fn expected_alone(
        &self,
        declared: &DeclaredCall<'_>,
        call: PassedCall<'_>,
        position: usize,
    ) -> ExpectedPlaces {
        let places = declared.part_places(position);
        let expected = ExpectedPlaces::of_pointers_at(places.known());
        if self.passes(call.callee, position) {
            expected.undecided_at(places.open())
        } else {
            expected
        }
    }

    fn passes(&self, callee: &TypedExpr, position: usize) -> bool {
        let templates = &self.program.templates.borrows;
        templates.read_template(callee, true, |template, _| {
            (template.operation().expression())
                .is_ok_and(|expression| PassedArguments::of(expression).contains(position))
        })
    }
}
