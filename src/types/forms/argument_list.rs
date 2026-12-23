use rustc_hash::FxHashMap;

use super::passed_argument::PassedArgument;
use super::{ArgumentListTyping, ArgumentTyping};
use crate::core::Expr;
use crate::diagnostic::Diagnostic;
use crate::types::borrowed_items::ArgumentSite;
use crate::types::expected_call::ExpectedCall;
use crate::types::passing::{SharedArguments, SharedVariables};
use crate::types::ty::Type;
use crate::types::typed::{Borrow, TypedArgument, TypedExpr};

struct ArgumentList<'a> {
    callee: Option<&'a TypedExpr>,
    expected: &'a ExpectedCall<'a>,
    arguments: &'a [Expr],
}

impl<C: ArgumentListTyping> ArgumentTyping for C {
    fn type_arguments(
        &mut self,
        callee: Option<&TypedExpr>,
        expected: &ExpectedCall<'_>,
        arguments: &[Expr],
    ) -> Result<Vec<TypedArgument>, Diagnostic> {
        ArgumentList::new(callee, expected, arguments).type_with(self)
    }

    fn pass_first_argument(
        &mut self,
        callee: &TypedExpr,
        parameters: &[Type],
        value: &TypedExpr,
    ) -> Result<Borrow, Diagnostic> {
        self.pass_call_argument(
            &ArgumentSite::first_of(callee),
            &parameters[ArgumentSite::FIRST_POSITION],
            value,
        )
    }
}

impl<'a> ArgumentList<'a> {
    fn new(
        callee: Option<&'a TypedExpr>,
        expected: &'a ExpectedCall<'a>,
        arguments: &'a [Expr],
    ) -> Self {
        Self {
            callee,
            expected,
            arguments,
        }
    }

    fn type_with<C: ArgumentListTyping>(
        &self,
        context: &mut C,
    ) -> Result<Vec<TypedArgument>, Diagnostic> {
        let shared = context.shared_variables(self.expected.parameters());
        let mut typed_arguments = self.infer_arguments(context, &shared)?;
        SharedArguments::new(context, self.callee)
            .pass(shared.groups(), &mut typed_arguments)
            .or_else(|diagnostic| context.continue_after(diagnostic))?;
        Ok(typed_arguments)
    }

    fn infer_arguments<C: ArgumentListTyping>(
        &self,
        context: &mut C,
        shared: &SharedVariables,
    ) -> Result<Vec<TypedArgument>, Diagnostic> {
        let mut typed_arguments = Vec::new();
        let mut values = ArgumentValues::of(self);
        for position in 0..self.arguments.len() {
            let value = values.infer(context, position)?;
            let borrow = if shared.contains(position) {
                Borrow::None
            } else {
                self.pass_or_continue(context, position, &value)?
            };
            typed_arguments.push(TypedArgument { value, borrow });
        }
        Ok(typed_arguments)
    }

    fn pass_or_continue<C: ArgumentListTyping>(
        &self,
        context: &mut C,
        position: usize,
        value: &TypedExpr,
    ) -> Result<Borrow, Diagnostic> {
        (self.passed_at(position).pass(context, value))
            .or_else(|diagnostic| context.continue_after(diagnostic).map(|()| Borrow::None))
    }

    fn passed_at(&self, position: usize) -> PassedArgument<'a> {
        PassedArgument::new(
            &self.expected.parameters()[position],
            &self.arguments[position],
            ArgumentSite::of(self.callee, position),
        )
    }
}

struct ArgumentValues<'l, 'a> {
    list: &'l ArgumentList<'a>,
    inferred_defaults: FxHashMap<usize, TypedExpr>,
}

impl<'l, 'a> ArgumentValues<'l, 'a> {
    fn of(list: &'l ArgumentList<'a>) -> Self {
        Self {
            list,
            inferred_defaults: FxHashMap::default(),
        }
    }

    fn infer<C: ArgumentListTyping>(
        &mut self,
        context: &mut C,
        position: usize,
    ) -> Result<TypedExpr, Diagnostic> {
        if let Some(default) = self.inferred_defaults.remove(&position) {
            return Ok(default);
        }
        let value = self.list.passed_at(position).infer(context)?;
        let Some(default_position) = self.default_beside(context, position, &value) else {
            return Ok(value);
        };
        self.infer_and_record_default_early(context, default_position)?;
        context.copy_out_if_allowed_beside(&self.inferred_defaults[&default_position], value)
    }

    fn default_beside<C: ArgumentListTyping>(
        &self,
        context: &C,
        position: usize,
        value: &TypedExpr,
    ) -> Option<usize> {
        let expected = self.list.expected;
        let returned_parameters = context.returned_parameter_positions(self.list.arguments);
        let precedes_returned_parameter =
            (returned_parameters.iter()).any(|other| *other > position);
        if !precedes_returned_parameter || expected.expects_borrow(context) {
            return None;
        }
        context
            .default_beside_lent_copy(expected.parameters(), position, value)
            .filter(|default| returned_parameters.contains(default))
    }

    fn infer_and_record_default_early<C: ArgumentListTyping>(
        &mut self,
        context: &mut C,
        default_position: usize,
    ) -> Result<(), Diagnostic> {
        let default = self.list.passed_at(default_position).infer(context)?;
        self.inferred_defaults.insert(default_position, default);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::types::expected_call::ExpectedCall;
    use crate::types::forms::ArgumentTyping;
    use crate::types::forms::argument_list_fixture::ArgumentListFixture;
    use crate::types::ty::Type;

    #[test]
    fn an_argument_holding_a_box_object_is_guided_by_the_parameter_referent() {
        let mut fixture = ArgumentListFixture::holding_box_objects();
        let parameters = [Type::shared(Type::bool())];

        fixture
            .type_arguments(
                None,
                &ExpectedCall::of_any_result(&parameters),
                &[ArgumentListFixture::argument()],
            )
            .expect("the argument types");

        assert_eq!(fixture.guiding_types(), [Type::bool()]);
    }
}
