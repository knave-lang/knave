use std::fmt;

use super::scaled_program::ScaledProgram;
use super::subject_growth::SubjectGrowth;
use crate::bench::GatedCounters;
use crate::known_problems::KnownProblem;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KnownSlowdown {
    program: &'static str,
    subject: &'static str,
    fixed_by: &'static str,
}

impl KnownSlowdown {
    const CHECK: &'static str = "check";
    const EMIT: &'static str = "emit";
    pub const ALL: [Self; 5] = [
        Self::new(ScaledProgram::CALL_CHAIN.name(), Self::EMIT, "rm-d2ad"),
        Self::new(
            ScaledProgram::CALL_CHAIN.name(),
            GatedCounters::ALLOCATIONS,
            "rm-d2ad",
        ),
        Self::new(
            ScaledProgram::CALL_CHAIN.name(),
            GatedCounters::ALLOCATED_BYTES,
            "rm-d2ad",
        ),
        Self::new(ScaledProgram::VEC_ARGUMENTS.name(), Self::CHECK, "rm-eb42"),
        Self::new(ScaledProgram::VEC_ARGUMENTS.name(), Self::EMIT, "rm-28e0"),
    ];

    pub const fn new(program: &'static str, subject: &'static str, fixed_by: &'static str) -> Self {
        Self {
            program,
            subject,
            fixed_by,
        }
    }
}

impl KnownProblem for KnownSlowdown {
    type Problem = SubjectGrowth;

    fn covers(&self, slowdown: &SubjectGrowth) -> bool {
        slowdown.is_of(self.program, self.subject)
    }
}

impl fmt::Display for KnownSlowdown {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "`{}` `{}`, which {} fixes",
            self.program, self.subject, self.fixed_by
        )
    }
}
