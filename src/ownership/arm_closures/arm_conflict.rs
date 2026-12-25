use super::closure_identity::ClosureIdentity;
use crate::ownership::loans::LabeledSpans;
use crate::source::Span;
use crate::types::{TypedExpr, TypedExprKind};

pub struct ArmConflict<'p> {
    choice: &'p TypedExpr,
    functions: [ArmFunction<'p>; 2],
}

impl<'p> ArmConflict<'p> {
    pub fn new(choice: &'p TypedExpr, functions: [ArmFunction<'p>; 2]) -> Self {
        Self { choice, functions }
    }

    pub fn choice(&self) -> &'p TypedExpr {
        self.choice
    }

    pub fn functions(&self) -> &[ArmFunction<'p>; 2] {
        &self.functions
    }

    pub fn is_reported_in(&self, reported: &LabeledSpans) -> bool {
        (self.functions.iter()).any(|function| match function.identity {
            ClosureIdentity::Literal(literal) => reported.labels(literal.span()),
            _ => false,
        })
    }
}

pub struct ArmFunction<'p> {
    span: Span,
    identity: ClosureIdentity<'p>,
}

impl<'p> ArmFunction<'p> {
    pub fn new(arm: &TypedExpr, identity: ClosureIdentity<'p>) -> Self {
        let span = match identity {
            ClosureIdentity::Literal(literal) if arm.span.contains(literal.span()) => {
                literal.span()
            }
            _ => Self::only_result(arm).span,
        };
        Self { span, identity }
    }

    pub fn span(&self) -> Span {
        self.span
    }

    pub fn identity(&self) -> &ClosureIdentity<'p> {
        &self.identity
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
