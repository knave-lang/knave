use crate::diagnostic::Diagnostic;
use crate::ownership::problems::OwnershipProblems;
use crate::ownership::promoted_constants::PromotedConstants;
use crate::types::{TypedExpr, TypedExprKind, TypedLambda};

pub(in crate::ownership) struct ReturnedFields<'p> {
    constants: PromotedConstants<'p>,
}

impl<'p> ReturnedFields<'p> {
    pub(in crate::ownership) fn new(constants: PromotedConstants<'p>) -> Self {
        Self { constants }
    }

    pub(in crate::ownership) fn check(&self, function: &TypedLambda) -> Vec<Diagnostic> {
        let mut problems = Vec::new();
        if let Some(tail) = function.body.tail() {
            self.collect(tail, &mut problems);
        }
        problems
    }

    fn collect(&self, returned: &TypedExpr, problems: &mut Vec<Diagnostic>) {
        match &returned.kind {
            TypedExprKind::Control(control) => {
                (control.tails().into_iter()).for_each(|tail| self.collect(tail, problems))
            }
            TypedExprKind::Variant(_, payloads, _) => {
                (payloads.iter()).for_each(|payload| self.collect(payload, problems));
            }
            _ => problems.extend(
                (self.constants.dropped_owner(returned))
                    .map(|dropped| OwnershipProblems::local_borrow(returned.span, &dropped)),
            ),
        }
    }
}
