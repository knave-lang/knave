use super::passed_argument::PassedArgument;
use super::{ArgumentListTyping, ChangeNotes, SyntheticCallSteps, UnknownResolution};
use crate::core::Expr;
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::borrowed_items::ArgumentSite;
use crate::types::synthetic_signature::SyntheticSignature;
use crate::types::ty::Type;
use crate::types::typed::{Borrow, TypedArgument, TypedExpr, TypedExprKind};

pub(in crate::types) struct SyntheticCall<'a> {
    pub(in crate::types) signature: SyntheticSignature<'a>,
    pub(in crate::types) value: TypedExpr,
    pub(in crate::types) arguments: &'a [Expr],
    pub(in crate::types) span: Span,
}

pub(in crate::types) trait SyntheticCalls {
    fn type_synthetic_call(&mut self, call: SyntheticCall<'_>) -> Result<TypedExpr, Diagnostic>;
}

struct TypedSyntheticCall<'a> {
    signature: SyntheticSignature<'a>,
    arguments: Vec<TypedArgument>,
    span: Span,
}

impl<C: ArgumentListTyping> SyntheticCalls for C {
    fn type_synthetic_call(&mut self, call: SyntheticCall<'_>) -> Result<TypedExpr, Diagnostic> {
        call.type_with(self)
    }
}

impl<C: ArgumentListTyping> SyntheticCallSteps for C {
    fn pass_argument(&mut self, parameter: &Type, value: &TypedExpr) -> Result<Borrow, Diagnostic> {
        let site = ArgumentSite::without_callee(SyntheticCall::UNREAD_POSITION_WITHOUT_CALLEE);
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
        call.finish(self)
    }
}

impl SyntheticCall<'_> {
    const UNREAD_POSITION_WITHOUT_CALLEE: usize = 0;

    fn type_with<C: ArgumentListTyping>(self, context: &mut C) -> Result<TypedExpr, Diagnostic> {
        let SyntheticCall {
            signature,
            value,
            arguments,
            span,
        } = self;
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
            let passed =
                PassedArgument::new(parameter, argument, ArgumentSite::without_callee(index));
            let value = passed.infer(context)?;
            let borrow = passed.pass(context, &value)?;
            typed_arguments.push(TypedArgument { value, borrow });
        }
        let call = TypedSyntheticCall {
            signature,
            arguments: typed_arguments,
            span,
        };
        Ok(call.finish(context))
    }
}

impl TypedSyntheticCall<'_> {
    fn finish<C: UnknownResolution + ChangeNotes>(self, context: &mut C) -> TypedExpr {
        let signature = self.signature.resolve(context);
        let result = signature.result.clone();
        let callee = signature.build_callee(self.span);
        context.note_call(&callee);
        TypedExpr {
            kind: TypedExprKind::Call(Box::new(callee), self.arguments.into()),
            ty: result,
            span: self.span,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::core::ClosureKind;
    use crate::types::forms::SyntheticCalls;
    use crate::types::forms::argument_list_fixture::ArgumentListFixture;
    use crate::types::ty::Type;
    use crate::types::typed::TypedExprKind;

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
    fn a_synthetic_call_is_noted_once() {
        let mut fixture = ArgumentListFixture::default();
        let call = ArgumentListFixture::synthetic_call(vec![Type::bool()], &[]);
        fixture.type_synthetic_call(call).expect("the call types");
        assert_eq!(fixture.noted_calls(), 1);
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
