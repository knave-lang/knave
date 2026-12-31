mod ended_round;
mod read_growth;
mod round_closing;
mod round_closing_sources;

use std::ops::ControlFlow;

use rustc_hash::FxHashSet;

use super::bounds::ImplBoundSeeds;
use super::fields::{PrivateReadVerdict, RoundFailure};
use super::instantiation::KnownUnreached;
use super::runs::CheckWork;
use super::typed::TypedProgram;
use crate::diagnostic::Diagnostics;
use crate::source::Span;

pub(super) use ended_round::EndedRound;
pub(super) use read_growth::ReadGrowth;
pub(super) use round_closing::RoundClosing;
pub(super) use round_closing_sources::RoundClosingSources;

pub(super) enum CheckRound {
    Checked(Box<TypedProgram>),
    Failed(Diagnostics),
    FailedWithProgram(RoundFailure, Box<TypedProgram>),
    Grown(RoundGrowth, CheckWork),
}

impl CheckRound {
    pub(super) fn typed(&self) -> Option<&TypedProgram> {
        match self {
            Self::Checked(typed) | Self::FailedWithProgram(_, typed) => Some(typed),
            Self::Failed(_) | Self::Grown(..) => None,
        }
    }

    pub(super) fn recording(mut self, unreached: &KnownUnreached) -> Self {
        if let Self::Checked(typed) | Self::FailedWithProgram(_, typed) = &mut self {
            unreached.record_in(typed);
        }
        self
    }

    pub(super) fn next(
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

pub(super) enum RoundGrowth {
    ImplBounds(ImplBoundSeeds),
    VectorBases(FxHashSet<Span>),
    Reads(ReadGrowth, PrivateReadVerdict),
}
