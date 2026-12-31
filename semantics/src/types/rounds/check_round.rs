mod ended_round;
mod read_growth;
mod round_closing;
mod round_closing_sources;

use std::ops::ControlFlow;

use rustc_hash::FxHashSet;

use crate::diagnostic::Diagnostics;
use crate::source::Span;
use crate::types::bounds::ImplBoundSeeds;
use crate::types::fields::{PrivateReadVerdict, RoundFailure};
use crate::types::instantiation::KnownUnreached;
use crate::types::rounds::CheckWork;
use crate::types::typed::TypedProgram;

pub(in crate::types) use ended_round::EndedRound;
pub(in crate::types) use read_growth::ReadGrowth;
pub(in crate::types) use round_closing::RoundClosing;
pub(in crate::types) use round_closing_sources::RoundClosingSources;

pub(in crate::types) enum CheckRound {
    Checked(Box<TypedProgram>),
    Failed(Diagnostics),
    FailedWithProgram(RoundFailure, Box<TypedProgram>),
    Grown(RoundGrowth, CheckWork),
}

impl CheckRound {
    pub(in crate::types) fn typed(&self) -> Option<&TypedProgram> {
        match self {
            Self::Checked(typed) | Self::FailedWithProgram(_, typed) => Some(typed),
            Self::Failed(_) | Self::Grown(..) => None,
        }
    }

    pub(in crate::types) fn recording(mut self, unreached: &KnownUnreached) -> Self {
        if let Self::Checked(typed) | Self::FailedWithProgram(_, typed) = &mut self {
            unreached.record_in(typed);
        }
        self
    }

    pub(in crate::types) fn next(
        self,
    ) -> ControlFlow<Result<TypedProgram, Diagnostics>, (RoundGrowth, CheckWork)> {
        match self {
            Self::Checked(typed) => ControlFlow::Break(Ok(*typed)),
            Self::Failed(diagnostics) => ControlFlow::Break(Err(diagnostics)),
            Self::FailedWithProgram(failure, _) => ControlFlow::Break(Err(failure.alone())),
            Self::Grown(growth, checking) => ControlFlow::Continue((growth, checking)),
        }
    }
}

pub(in crate::types) enum RoundGrowth {
    ImplBounds(ImplBoundSeeds),
    VectorBases(FxHashSet<Span>),
    Reads(ReadGrowth, PrivateReadVerdict),
}
