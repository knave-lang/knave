use super::closure_identity::ClosureIdentity;
use crate::ownership::loans::LabeledSpans;
use crate::source::Span;
use crate::types::{TypedExpr, TypedExprKind};

pub struct ArmConflict<'p> {
    pub choice: &'p TypedExpr,
    pub functions: [ArmFunction<'p>; 2],
}

impl ArmConflict<'_> {
    pub fn is_reported_in(&self, reported: &LabeledSpans) -> bool {
        (self.functions.iter()).any(|function| match function.identity {
            ClosureIdentity::Literal(literal) => reported.labels(literal.span),
            _ => false,
        })
    }
}

pub struct ArmFunction<'p> {
    pub span: Span,
    pub identity: ClosureIdentity<'p>,
}

impl<'p> ArmFunction<'p> {
    pub fn new(arm: &TypedExpr, identity: ClosureIdentity<'p>) -> Self {
        let span = match identity {
            ClosureIdentity::Literal(literal) if arm.span.contains(literal.span) => literal.span,
            _ => Self::only_result(arm).span,
        };
        Self { span, identity }
    }

    fn only_result(arm: &TypedExpr) -> &TypedExpr {
        let mut result = arm;
        while let TypedExprKind::Control(control) = &result.kind
            && let [only] = control.results()[..]
        {
            result = only;
        }
        result
    }
}
