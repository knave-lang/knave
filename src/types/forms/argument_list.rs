use super::{
    ArgumentListTyping, ArgumentTyping, SyntheticCallSteps, SyntheticCalls, UnknownResolution,
};
use crate::core::{ClosureKind, Expr, ExprKind};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::borrowed_items::ArgumentSite;
use crate::types::function_shape::FunctionShape;
use crate::types::passing::{SharedArguments, SharedVariables};
use crate::types::rust_leaf::RustLeaf;
use crate::types::synthetic_call::SyntheticCall;
use crate::types::synthetic_signature::SyntheticSignature;
use crate::types::ty::Type;
use crate::types::typed::{Borrow, TypedArgument, TypedExpr, TypedExprKind};

struct ArgumentList<'a> {
    callee: Option<&'a TypedExpr>,
    parameters: &'a [Type],
    arguments: &'a [Expr],
}

struct PassedArgument<'a> {
    parameter: &'a Type,
    argument: &'a Expr,
    site: ArgumentSite<'a>,
}

struct TypedSyntheticCall<'a> {
    signature: SyntheticSignature<'a>,
    arguments: Vec<TypedArgument>,
    span: Span,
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

impl<C: ArgumentListTyping> SyntheticCalls for C {
    fn type_synthetic_call(&mut self, call: SyntheticCall<'_>) -> Result<TypedExpr, Diagnostic> {
        ArgumentList::synthetic_call_with_value(self, call)
    }
}

impl<C: ArgumentListTyping> SyntheticCallSteps for C {
    fn pass_argument(&mut self, parameter: &Type, value: &TypedExpr) -> Result<Borrow, Diagnostic> {
        let site = ArgumentSite::without_callee(ArgumentList::UNREAD_POSITION_WITHOUT_CALLEE);
        self.pass_call_argument(&site, parameter, value)
    }

    fn finish_call(
        &mut self,
        signature: SyntheticSignature<'_>,
        arguments: Vec<TypedArgument>,
        span: Span,
    ) -> TypedExpr {
        let call = TypedSyntheticCall {
            signature,
            arguments,
            span,
        };
        ArgumentList::finish_synthetic_call(self, call)
    }
}

impl<'a> ArgumentList<'a> {
    const UNREAD_POSITION_WITHOUT_CALLEE: usize = 0;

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
            let passed = PassedArgument {
                parameter,
                argument,
                site: ArgumentSite::of(self.callee, position),
            };
            let value = Self::infer_argument(context, &passed)?;
            let borrow = if shared.contains(position) {
                Borrow::None
            } else {
                context.pass_call_argument(&passed.site, parameter, &value)?
            };
            typed_arguments.push(TypedArgument { value, borrow });
        }
        Ok(typed_arguments)
    }

    fn synthetic_call_with_value<C: ArgumentListTyping>(
        context: &mut C,
        call: SyntheticCall<'_>,
    ) -> Result<TypedExpr, Diagnostic> {
        let SyntheticCall {
            signature,
            value,
            arguments,
            span,
        } = call;
        let mut typed_arguments = Vec::with_capacity(signature.parameters.len());
        let borrow = context.pass_call_argument(
            &ArgumentSite::without_callee(ArgumentSite::FIRST_POSITION),
            &signature.parameters[ArgumentSite::FIRST_POSITION],
            &value,
        )?;
        typed_arguments.push(TypedArgument { value, borrow });
        for (position, argument) in arguments.iter().enumerate() {
            let index = position + 1;
            let parameter = &signature.parameters[index];
            let passed = PassedArgument {
                parameter,
                argument,
                site: ArgumentSite::without_callee(index),
            };
            let value = Self::infer_argument(context, &passed)?;
            let borrow = context.pass_call_argument(&passed.site, parameter, &value)?;
            typed_arguments.push(TypedArgument { value, borrow });
        }
        let call = TypedSyntheticCall {
            signature,
            arguments: typed_arguments,
            span,
        };
        Ok(Self::finish_synthetic_call(context, call))
    }

    fn infer_argument<C: ArgumentListTyping>(
        context: &mut C,
        passed: &PassedArgument<'_>,
    ) -> Result<TypedExpr, Diagnostic> {
        let parameter = passed.parameter;
        let argument = passed.argument;
        let ExprKind::Fn(lambda) = argument.kind() else {
            let expected = parameter.clone().without_reference();
            let value = if context.contains_box_object(&expected) {
                context.type_child_guided_by(argument, &expected)?
            } else {
                context.type_child(argument)?
            };
            let value = context.wrap_function_value(parameter, value)?;
            return context.iterate_argument(parameter, &passed.site, value);
        };
        match context.shallow(parameter) {
            Type::Function(_, parameters, result) if parameters.len() == lambda.params.len() => {
                let shape = FunctionShape {
                    parameters,
                    result: *result,
                };
                context.type_closure_argument(lambda, argument.span(), &shape)
            }
            _ => context.type_child(argument),
        }
    }

    fn finish_synthetic_call<C: UnknownResolution>(
        context: &C,
        call: TypedSyntheticCall<'_>,
    ) -> TypedExpr {
        let signature = Self::resolved_signature(context, call.signature);
        let result = signature.result.clone();
        let callee = Self::rust_template(signature, call.span);
        TypedExpr {
            kind: TypedExprKind::Call(Box::new(callee), call.arguments),
            ty: result,
            span: call.span,
        }
    }

    fn resolved_signature<'s, C: UnknownResolution>(
        context: &C,
        signature: SyntheticSignature<'s>,
    ) -> SyntheticSignature<'s> {
        SyntheticSignature {
            template: signature.template,
            parameters: signature
                .parameters
                .iter()
                .map(|parameter| context.resolve(parameter))
                .collect(),
            result: context.resolve(&signature.result),
        }
    }

    fn rust_template(signature: SyntheticSignature<'_>, span: Span) -> TypedExpr {
        let ty = Type::Function(
            ClosureKind::Fn,
            signature.parameters,
            Box::new(signature.result),
        );
        RustLeaf::new(signature.template).typed(ty, span)
    }
}

#[cfg(test)]
mod tests {
    use crate::core::ClosureKind;
    use crate::types::forms::argument_list_fixture::ArgumentListFixture;
    use crate::types::forms::{ArgumentTyping, SyntheticCalls};
    use crate::types::ty::Type;
    use crate::types::typed::TypedExprKind;

    #[test]
    fn an_argument_holding_a_box_object_is_guided_by_the_parameter_referent() {
        let mut fixture = ArgumentListFixture::holding_box_objects();
        let parameters = [Type::shared(Type::bool())];

        fixture
            .type_arguments(None, &parameters, &[ArgumentListFixture::argument()])
            .expect("the argument types");

        assert_eq!(fixture.guiding_types(), [Type::bool()]);
    }

    #[test]
    fn a_synthetic_call_passes_each_argument_at_its_position() {
        let mut fixture = ArgumentListFixture::default();
        let arguments = [ArgumentListFixture::argument()];
        let call =
            ArgumentListFixture::synthetic_call(vec![Type::bool(), Type::bool()], &arguments);

        fixture.type_synthetic_call(call).expect("the call types");

        assert_eq!(fixture.passed_positions(), [0, 1]);
    }

    #[test]
    fn a_synthetic_call_calls_its_template_at_the_resolved_signature() {
        let mut fixture = ArgumentListFixture::default();
        let call = ArgumentListFixture::synthetic_call(vec![ArgumentListFixture::unknown()], &[]);

        let typed = fixture.type_synthetic_call(call).expect("the call types");

        let TypedExprKind::Call(template, _) = &typed.kind else {
            panic!("a synthetic call types as a call");
        };
        let resolved = Type::Function(ClosureKind::Fn, vec![Type::bool()], Box::new(Type::bool()));
        assert_eq!((&template.ty, &typed.ty), (&resolved, &Type::bool()));
    }
}
