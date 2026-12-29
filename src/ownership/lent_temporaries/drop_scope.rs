use super::dropped_temporaries::DroppedTemporaries;
use crate::types::owners::ExtendedTemporaries;
use crate::types::{TypedExpr, TypedProgram};

#[derive(Clone, Copy)]
pub(super) enum DropScope<'e> {
    Call,
    LoopStart(&'e TypedExpr),
    LiftedFrom(&'e TypedExpr),
}

#[derive(PartialEq, Eq, Hash)]
pub(super) enum ScopeKey {
    Call,
    LoopStart(*const TypedExpr),
    LiftedFrom(*const TypedExpr),
}

impl<'e> DropScope<'e> {
    pub(super) fn key(self) -> ScopeKey {
        match self {
            Self::Call => ScopeKey::Call,
            Self::LoopStart(start) => ScopeKey::LoopStart(start),
            Self::LiftedFrom(value) => ScopeKey::LiftedFrom(value),
        }
    }

    pub(super) fn of_an_argument(
        argument: &'e TypedExpr,
        call: &TypedExpr,
        program: &TypedProgram,
    ) -> Self {
        if program.type_holds_borrow(&call.ty) {
            Self::LiftedFrom(argument)
        } else {
            Self::Call
        }
    }

    pub(super) fn at_a_loop_start(self, start: &'e TypedExpr) -> Self {
        match self {
            Self::LiftedFrom(_) => self,
            _ => Self::LoopStart(start),
        }
    }

    pub(super) fn ends_before_the_result(self) -> bool {
        !matches!(self, Self::LiftedFrom(_))
    }

    pub(super) fn lifts(self, temporary: &TypedExpr, program: &TypedProgram) -> bool {
        match self {
            Self::LiftedFrom(value) => {
                ExtendedTemporaries::by_the_emitter(value, program).include(temporary)
            }
            _ => false,
        }
    }

    pub(super) fn dropped_with_a_block<'p>(
        self,
        program: &'p TypedProgram,
    ) -> DroppedTemporaries<'p> {
        match self {
            Self::Call => DroppedTemporaries::All,
            Self::LoopStart(start) => {
                DroppedTemporaries::NotExtended(ExtendedTemporaries::by_rust(start, program))
            }
            Self::LiftedFrom(value) => {
                DroppedTemporaries::NotExtended(ExtendedTemporaries::by_the_emitter(value, program))
            }
        }
    }

    pub(super) fn dropped_with_the_statement_of<'p>(
        self,
        value: &TypedExpr,
        program: &'p TypedProgram,
    ) -> DroppedTemporaries<'p> {
        DroppedTemporaries::NotExtended(if self.ends_before_the_result() {
            ExtendedTemporaries::by_rust(value, program)
        } else {
            ExtendedTemporaries::by_the_emitter(value, program)
        })
    }
}
