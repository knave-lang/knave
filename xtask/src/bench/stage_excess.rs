use std::collections::BTreeMap;
use std::fmt;

use super::table::GroupedCount;

#[derive(Debug, PartialEq, Eq)]
pub struct StageExcess {
    stages: BTreeMap<String, u64>,
    total: u64,
}

impl StageExcess {
    pub fn new(stages: BTreeMap<String, u64>, total: u64) -> Self {
        Self { stages, total }
    }

    fn listed_stages(&self) -> String {
        self.stages
            .iter()
            .map(|(stage, instructions)| format!("`{stage}` {}", GroupedCount::new(*instructions)))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

impl fmt::Display for StageExcess {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the stage rows add up to {} instructions, more than the {} of the whole run, \
             so two rows count the same work: {}",
            GroupedCount::new(self.stages.values().sum()),
            GroupedCount::new(self.total),
            self.listed_stages()
        )
    }
}
