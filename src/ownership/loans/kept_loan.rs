use super::keeper::Keeper;
use super::lent_place::LentPlace;
use super::lent_temporary_value::LentTemporaryValue;
use crate::source::Span;

pub struct KeptLoan<'l> {
    pub lent: KeptBorrow<'l>,
    pub keeper: Keeper,
}

pub enum KeptBorrow<'l> {
    Temporary(LentTemporaryValue),
    Local {
        place: LentPlace<'l>,
        owner: Span,
        built_at: Option<Span>,
    },
    Argument {
        stored: Span,
        parameter: Span,
    },
}

impl KeptLoan<'_> {
    pub fn built_at(&self) -> Option<Span> {
        match self.lent {
            KeptBorrow::Temporary(_) | KeptBorrow::Argument { .. } => None,
            KeptBorrow::Local { built_at, .. } => built_at,
        }
    }
}
