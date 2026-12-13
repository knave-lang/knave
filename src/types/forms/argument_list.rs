use super::passed_argument::PassedArgument;
use super::{ArgumentListTyping, ArgumentTyping};
use crate::core::Expr;
use crate::diagnostic::Diagnostic;
use crate::types::borrowed_items::ArgumentSite;
use crate::types::passing::{SharedArguments, SharedVariables};
use crate::types::ty::Type;
use crate::types::typed::{Borrow, TypedArgument, TypedExpr};

struct ArgumentList<'a> {
    callee: Option<&'a TypedExpr>,
    parameters: &'a [Type],
    arguments: &'a [Expr],
}

impl<C: ArgumentListTyping> ArgumentTyping for C {
    fn type_arguments(
        &mut self,
        callee: Option<&TypedExpr>,
        parameters: &[Type],
        arguments: &[Expr],
    ) -> Result<Vec<TypedArgument>, Diagnostic> {
        ArgumentList::new(callee, parameters, arguments).type_with(self)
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
    fn new(callee: Option<&'a TypedExpr>, parameters: &'a [Type], arguments: &'a [Expr]) -> Self {
        Self {
            callee,
            parameters,
            arguments,
        }
    }

    fn type_with<C: ArgumentListTyping>(
        &self,
        context: &mut C,
    ) -> Result<Vec<TypedArgument>, Diagnostic> {
        let shared = context.shared_variables(self.parameters);
        let mut typed_arguments = self.infer_arguments(context, &shared)?;
        SharedArguments::new(context, self.callee).pass(shared.groups(), &mut typed_arguments)?;
        Ok(typed_arguments)
    }

    fn infer_arguments<C: ArgumentListTyping>(
        &self,
        context: &mut C,
        shared: &SharedVariables,
    ) -> Result<Vec<TypedArgument>, Diagnostic> {
        let mut typed_arguments = Vec::new();
        for (position, (parameter, argument)) in
            self.parameters.iter().zip(self.arguments).enumerate()
        {
            let passed =
                PassedArgument::new(parameter, argument, ArgumentSite::of(self.callee, position));
            let value = passed.infer(context)?;
            let borrow = if shared.contains(position) {
                Borrow::None
            } else {
                passed.pass(context, &value)?
            };
            typed_arguments.push(TypedArgument { value, borrow });
        }
        Ok(typed_arguments)
    }
}

#[cfg(test)]
mod tests {
    use crate::types::forms::ArgumentTyping;
    use crate::types::forms::argument_list_fixture::ArgumentListFixture;
    use crate::types::ty::Type;

    #[test]
    fn an_argument_holding_a_box_object_is_guided_by_the_parameter_referent() {
        let mut fixture = ArgumentListFixture::holding_box_objects();
        let parameters = [Type::shared(Type::bool())];

        fixture
            .type_arguments(None, &parameters, &[ArgumentListFixture::argument()])
            .expect("the argument types");

        assert_eq!(fixture.guiding_types(), [Type::bool()]);
    }
}
