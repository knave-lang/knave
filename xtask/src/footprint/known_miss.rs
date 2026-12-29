use std::fmt;

use super::footprint_measure::FootprintMeasure;
use super::footprint_row::FootprintRow;
use crate::known_problems::KnownProblem;

pub struct KnownMiss {
    measure: FootprintMeasure,
    met_by: &'static str,
}

impl KnownMiss {
    const INTERPRETED_COMMANDS: &'static str = "rm-3985";
    pub const ALL: [Self; 6] = [
        Self::new(FootprintMeasure::CYCLE_CPU, Self::INTERPRETED_COMMANDS),
        Self::new(
            FootprintMeasure::LARGEST_PROCESS,
            Self::INTERPRETED_COMMANDS,
        ),
        Self::new(FootprintMeasure::SESSION_MEMORY, Self::INTERPRETED_COMMANDS),
        Self::new(
            FootprintMeasure::MEMORY_TOGETHER,
            Self::INTERPRETED_COMMANDS,
        ),
        Self::new(FootprintMeasure::DISK, Self::INTERPRETED_COMMANDS),
        Self::new(FootprintMeasure::WORK_RATIO, Self::INTERPRETED_COMMANDS),
    ];

    pub const fn new(measure: FootprintMeasure, met_by: &'static str) -> Self {
        Self { measure, met_by }
    }
}

impl KnownProblem for KnownMiss {
    type Problem = FootprintRow;

    fn covers(&self, row: &FootprintRow) -> bool {
        row.is_of(&self.measure)
    }
}

impl fmt::Display for KnownMiss {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}, listed for {}",
            self.measure.name(),
            self.met_by
        )
    }
}
