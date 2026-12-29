use super::footprint_row::FootprintRow;
use super::known_miss::KnownMiss;
use crate::failure::TaskFailure;
use crate::known_problems::{KnownProblemsVerdict, VerdictWording};

pub struct FootprintVerdict<'a> {
    misses: Vec<&'a FootprintRow>,
    known: &'a [KnownMiss],
}

impl<'a> FootprintVerdict<'a> {
    pub fn new(rows: &'a [FootprintRow], known: &'a [KnownMiss]) -> Self {
        let misses = rows.iter().filter(|row| !row.meets_target()).collect();
        Self { misses, known }
    }

    pub fn check(self) -> Result<String, TaskFailure> {
        let wording = self.wording();
        KnownProblemsVerdict::new(self.misses, self.known, wording).check()
    }

    fn wording(&self) -> VerdictWording {
        VerdictWording {
            new_problems: "These footprints exceed their targets, and `KnownMiss::ALL` does not \
                           list them. Only the project owner approves a new entry:"
                .to_string(),
            stale_entries: "These footprints meet their targets. Remove their entries from \
                            `KnownMiss::ALL`:"
                .to_string(),
            pass_line: format!(
                "Every target is met except the {} known misses.\n",
                self.known.len()
            ),
        }
    }
}
