use super::local_borrows::LocalBorrows;
use super::problems::OwnershipProblems;
use super::promoted_constants::PromotedConstants;
use crate::diagnostic::Diagnostic;
use crate::types::{TypedExpr, TypedExprKind, TypedLambda, TypedProgram};

pub(super) struct ReturnedFields<'p> {
    program: &'p TypedProgram,
    constants: PromotedConstants<'p>,
}

impl<'p> ReturnedFields<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            constants: PromotedConstants::new(program),
        }
    }

    pub(super) fn check(&self) -> Vec<Diagnostic> {
        let modules = self.program.modules.iter();
        modules
            .flat_map(|module| &module.definitions)
            .flat_map(|definition| Self::functions_in(&definition.value))
            .filter_map(|function| function.body.tail())
            .flat_map(Self::returned_by)
            .filter_map(|returned| {
                let dropped = self.constants.dropped_owner(returned)?;
                Some(OwnershipProblems::local_borrow(returned.span, &dropped))
            })
            .collect()
    }

    fn functions_in(value: &TypedExpr) -> impl Iterator<Item = &TypedLambda> {
        let function = value.lambda_value();
        function.into_iter().chain(LocalBorrows::closures_in(value))
    }

    fn returned_by(value: &TypedExpr) -> Vec<&TypedExpr> {
        let parts: Vec<&TypedExpr> = match &value.kind {
            TypedExprKind::Control(control) => control.tails().into_iter().collect(),
            TypedExprKind::Variant(_, payloads, _) => payloads.iter().collect(),
            _ => return vec![value],
        };
        parts.into_iter().flat_map(Self::returned_by).collect()
    }
}
