use super::{
    ArgumentListTyping, ArgumentTyping, SyntheticCallSteps, SyntheticCalls, UnknownResolution,
};
use crate::core::{Expr, ExprKind};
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
        let signature = ArgumentList::resolved_signature(self, signature);
        ArgumentList::finish_synthetic_call(signature, arguments, span)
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
            let site = ArgumentSite::of(self.callee, position);
            let value = self.infer_argument(context, argument, &site)?;
            let borrow = if shared.contains(position) {
                Borrow::None
            } else {
                context.pass_call_argument(&site, parameter, &value)?
            };
            typed_arguments.push(TypedArgument { value, borrow });
        }
        Ok(typed_arguments)
    }

    fn infer_argument<C: ArgumentListTyping>(
        &self,
        context: &mut C,
        argument: &Expr,
        site: &ArgumentSite<'_>,
    ) -> Result<TypedExpr, Diagnostic> {
        let parameter = &self.parameters[site.position];
        let ExprKind::Fn(lambda) = argument.kind() else {
            let expected = parameter.clone().without_reference();
            let value = if context.contains_box_object(&expected) {
                context.type_child_guided_by(argument, &expected)?
            } else {
                context.type_child(argument)?
            };
            let value = context.wrap_function_value(parameter, value)?;
            return context.iterate_argument(parameter, site, value);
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
        let list = ArgumentList::new(None, &signature.parameters, arguments);
        for (position, argument) in arguments.iter().enumerate() {
            let index = position + 1;
            let site = ArgumentSite::without_callee(index);
            let value = list.infer_argument(context, argument, &site)?;
            let borrow = context.pass_call_argument(&site, &signature.parameters[index], &value)?;
            typed_arguments.push(TypedArgument { value, borrow });
        }
        let signature = Self::resolved_signature(context, signature);
        Ok(Self::finish_synthetic_call(
            signature,
            typed_arguments,
            span,
        ))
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

    fn finish_synthetic_call(
        signature: SyntheticSignature<'_>,
        typed_arguments: Vec<TypedArgument>,
        span: Span,
    ) -> TypedExpr {
        let result = signature.result.clone();
        let callee = Self::rust_template(signature, span);
        TypedExpr {
            kind: TypedExprKind::Call(Box::new(callee), typed_arguments),
            ty: result,
            span,
        }
    }

    fn rust_template(signature: SyntheticSignature<'_>, span: Span) -> TypedExpr {
        let ty = Type::Function(
            crate::types::ClosureKind::Fn,
            signature.parameters,
            Box::new(signature.result),
        );
        RustLeaf::new(signature.template).typed(ty, span)
    }
}
