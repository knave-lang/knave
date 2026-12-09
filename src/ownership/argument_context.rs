use super::functions::ParamMode;
use crate::types::{Borrow, TypedArgument};

pub(super) struct ArgumentContext<'a> {
    argument: &'a TypedArgument,
    callee_mode: Option<ParamMode>,
}

impl<'a> ArgumentContext<'a> {
    pub(super) fn new(argument: &'a TypedArgument, callee_mode: Option<ParamMode>) -> Self {
        Self {
            argument,
            callee_mode,
        }
    }

    pub(super) fn mode(&self) -> ParamMode {
        match self.argument.borrow {
            Borrow::Passthrough if self.changes_field_place() => ParamMode::Mut,
            Borrow::Shared | Borrow::Passthrough | Borrow::Deref(_) | Borrow::Collapse(_) => {
                ParamMode::Ref
            }
            Borrow::Mutable | Borrow::Reborrow => ParamMode::Mut,
            Borrow::None => self.callee_mode.map_or(ParamMode::Own, Self::passed_mode),
            Borrow::Pending(_) => unreachable!("the type checker decides every pending borrow"),
        }
    }

    fn changes_field_place(&self) -> bool {
        self.callee_mode == Some(ParamMode::Mut) && self.argument.passes_field_place_through()
    }

    fn passed_mode(callee_mode: ParamMode) -> ParamMode {
        match callee_mode {
            ParamMode::Ref | ParamMode::Mut => callee_mode,
            ParamMode::Copy | ParamMode::Own => ParamMode::Own,
        }
    }
}
