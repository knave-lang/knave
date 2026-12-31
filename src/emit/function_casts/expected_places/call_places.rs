use super::ExpectedPlaces;
use super::declared_call::DeclaredCall;
use crate::core::PassedArguments;
use crate::emit::function_casts::enclosing_statements::{EnclosingStatement, EnclosingStatements};
use crate::emit::function_casts::expectation::Expectation;
use crate::emit::lent_renderings::LentRenderings;
use crate::emit::plan::EmitPlan;
use crate::emit::shared_functions::Signatures;
use crate::types::{PassedCall, TypedExpr, TypedProgram};

pub(in crate::emit::function_casts) struct CallPlaces<'a> {
    program: &'a TypedProgram,
    signatures: Signatures<'a>,
    renderings: LentRenderings<'a>,
    statements: EnclosingStatements<'a>,
}

impl<'a> CallPlaces<'a> {
    pub(in crate::emit::function_casts) fn new(
        program: &'a TypedProgram,
        plan: &'a EmitPlan<'a>,
        definition: &'a TypedExpr,
    ) -> Self {
        Self {
            program,
            signatures: Signatures::new(program, plan),
            renderings: LentRenderings::new(program, plan),
            statements: EnclosingStatements::new(program, plan, definition),
        }
    }

    pub(in crate::emit::function_casts) fn enter(&mut self, statement: EnclosingStatement<'a>) {
        self.statements.enter(statement);
    }

    pub(in crate::emit::function_casts) fn leave(&mut self) {
        self.statements.leave();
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
        let places = if self.lends_an_array(call, position) {
            declared.item_places(position)
        } else {
            declared.part_places(position)
        };
        let expected = ExpectedPlaces::unknown().pointing_at(places.known());
        if self.passes(call.callee, position) {
            expected.undecided_at(places.open())
        } else {
            expected
        }
    }

    fn lends_an_array(&self, call: PassedCall<'_>, position: usize) -> bool {
        let argument = &call.arguments[position];
        if !argument.value.ty.holds_function() {
            return false;
        }
        let rendering =
            (self.renderings).at(argument, &|declared| declared.at(call.callee, position));
        rendering.is_some_and(|(_, array)| !self.statements.lift(array))
    }

    fn passes(&self, callee: &TypedExpr, position: usize) -> bool {
        let templates = &self.program.templates.borrows;
        templates.read_template(callee, true, |template, _| {
            (template.operation().expression())
                .is_ok_and(|expression| PassedArguments::of(expression).contains(position))
        })
    }
}
