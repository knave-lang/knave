use super::left_scopes::LeftScopes;
use super::lent_value::LentValue;
use super::value_types::ValueTypes;
use crate::diagnostic::{Diagnostic, DiagnosticCode};
use crate::types::TypedProgram;

#[derive(Clone, Copy)]
pub(super) enum Refutation {
    ValueIsCopied,
    NoBorrowLeaves,
    LentValueIsCopied,
}

impl Refutation {
    const LISTED: [(DiagnosticCode, Self); 4] = [
        (DiagnosticCode::USE_AFTER_MOVE, Self::ValueIsCopied),
        (DiagnosticCode::LOCAL_BORROW, Self::NoBorrowLeaves),
        (DiagnosticCode::CONFLICTS_WITH_LOAN, Self::LentValueIsCopied),
        (DiagnosticCode::MOVED_WHILE_LENT, Self::LentValueIsCopied),
    ];

    pub(super) fn of(error: &Diagnostic, program: &TypedProgram) -> Option<Self> {
        Self::of_errors_like(error).filter(|refutation| refutation.may_reach(error, program))
    }

    fn of_errors_like(error: &Diagnostic) -> Option<Self> {
        (Self::LISTED.iter())
            .find(|(code, _)| error.code() == Some(code))
            .map(|(_, refutation)| *refutation)
    }

    fn may_reach(self, error: &Diagnostic, program: &TypedProgram) -> bool {
        !self.concerns_the_lent_value() || !LentValue::of(error, program).has_a_written_borrow()
    }

    pub(super) fn concerns_the_lent_value(self) -> bool {
        matches!(self, Self::LentValueIsCopied)
    }

    pub(super) fn may_come_after(self, program: &TypedProgram, error: &Diagnostic) -> bool {
        match self {
            Self::ValueIsCopied | Self::NoBorrowLeaves => {
                ValueTypes::at(error.primary().span(), program).are_learned_after(program)
            }
            Self::LentValueIsCopied => LentValue::of(error, program).may_be_copied_later(),
        }
    }

    pub(super) fn is_shown_by(self, program: &TypedProgram, error: &Diagnostic) -> bool {
        match self {
            Self::ValueIsCopied => {
                ValueTypes::at(error.primary().span(), program).are_copied(program)
            }
            Self::NoBorrowLeaves => {
                !(LeftScopes::of(error, program).values()).may_hold_a_borrow(program)
            }
            Self::LentValueIsCopied => LentValue::of(error, program).is_copied(),
        }
    }
}
