use super::left_scopes::LeftScopes;
use super::value_types::ValueTypes;
use crate::diagnostic::{Diagnostic, DiagnosticCode};
use crate::types::TypedProgram;

#[derive(Clone, Copy)]
pub(super) enum Refutation {
    ValueIsCopied,
    NoBorrowLeaves,
}

impl Refutation {
    const LISTED: [(DiagnosticCode, Self); 2] = [
        (DiagnosticCode::USE_AFTER_MOVE, Self::ValueIsCopied),
        (DiagnosticCode::LOCAL_BORROW, Self::NoBorrowLeaves),
    ];

    pub(super) fn of_errors_like(error: &Diagnostic) -> Option<Self> {
        (Self::LISTED.iter())
            .find(|(code, _)| error.code() == Some(code))
            .map(|(_, refutation)| *refutation)
    }

    pub(super) fn is_shown_by(self, program: &TypedProgram, error: &Diagnostic) -> bool {
        match self {
            Self::ValueIsCopied => {
                ValueTypes::at(error.primary().span(), program).are_copied(program)
            }
            Self::NoBorrowLeaves => {
                !(LeftScopes::of(error, program).values()).may_hold_a_borrow(program)
            }
        }
    }
}
