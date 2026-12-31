use super::mut_borrow_problems::MutBorrowProblems;
use crate::core::ReferenceKind;
use crate::diagnostic::{Diagnostic, DiagnosticCode};
use crate::types::passing::SharedGroup;
use crate::types::typed::{TypedArgument, TypedExpr, TypedExprKind};

pub(in crate::types) struct WrittenMutBlame<'a> {
    group: &'a SharedGroup,
    arguments: &'a [TypedArgument],
}

impl<'a> WrittenMutBlame<'a> {
    pub(in crate::types) fn new(group: &'a SharedGroup, arguments: &'a [TypedArgument]) -> Self {
        Self { group, arguments }
    }

    pub(in crate::types) fn blame(&self, copy: usize, diagnostic: Diagnostic) -> Diagnostic {
        match self.written_mut() {
            Some((written_mut, place)) if Self::blames_a_copy(&diagnostic) => {
                MutBorrowProblems::written_mut_beside_copy(
                    written_mut.span,
                    place.span,
                    self.arguments[copy].value.span,
                )
            }
            _ => diagnostic,
        }
    }

    fn blames_a_copy(diagnostic: &Diagnostic) -> bool {
        diagnostic.code() == Some(&DiagnosticCode::MUT_BORROW_OF_COPY)
    }

    fn written_mut(&self) -> Option<(&TypedExpr, &TypedExpr)> {
        self.group
            .positions()
            .map(|position| &self.arguments[position].value)
            .find_map(|value| match &value.kind {
                TypedExprKind::Borrow(ReferenceKind::Mutable, place) => Some((value, &**place)),
                _ => None,
            })
    }
}
