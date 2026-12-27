use super::GrowthPolicy;
use crate::bench::growth_change::GrowthChange;
use crate::bench::missing_subject::MissingSubject;
use crate::bench::results::{ProgramResult, ResultSet};

pub trait GrowthSubjects {
    const POLICY: &'static GrowthPolicy;

    fn unchecked_reason(baseline: &ResultSet) -> Option<&'static str>;

    fn changes_of<'a>(
        baseline: &'a ProgramResult,
        candidate: &'a ProgramResult,
    ) -> Vec<GrowthChange<'a>>;

    fn missing_of<'a>(
        baseline: &'a ProgramResult,
        candidate: Option<&'a ProgramResult>,
    ) -> Vec<MissingSubject<'a>>;
}
