use std::collections::BTreeMap;

use super::change::Change;
use super::stage_excess::StageExcess;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Measurement {
    stages: BTreeMap<String, u64>,
    other: u64,
    total: u64,
}

impl Measurement {
    pub const OTHER: &'static str = "other";
    pub const TOTAL: &'static str = "total";

    pub fn new(stages: BTreeMap<String, u64>, total: u64) -> Result<Self, StageExcess> {
        match total.checked_sub(stages.values().sum()) {
            Some(other) => Ok(Self {
                stages,
                other,
                total,
            }),
            None => Err(StageExcess::new(stages, total)),
        }
    }

    pub fn modules(&self) -> impl Iterator<Item = &str> {
        self.stages.keys().map(String::as_str)
    }

    pub fn rows(&self) -> impl Iterator<Item = (&str, u64)> {
        self.stages
            .iter()
            .map(|(stage, instructions)| (stage.as_str(), *instructions))
            .chain([(Self::OTHER, self.other), (Self::TOTAL, self.total)])
    }

    pub fn total(&self) -> u64 {
        self.total
    }

    pub fn is_at_least_percent_of_total(&self, instructions: u64, percent: u64) -> bool {
        instructions * Change::WHOLE_PERCENT >= self.total * percent
    }

    pub fn change_of(&self, stage: &str, after: &Measurement) -> Change {
        let count_of = |measurement: &Measurement| measurement.instructions_of(stage).unwrap_or(0);
        Change::new(count_of(self), count_of(after))
    }

    pub fn instructions_of(&self, stage: &str) -> Option<u64> {
        self.rows()
            .find(|(name, _)| *name == stage)
            .map(|(_, instructions)| instructions)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn charges_the_unstaged_remainder_to_other() {
        let stages = BTreeMap::from([("emit".to_string(), 30)]);
        let measurement = Measurement::new(stages, 100).unwrap();
        assert_eq!(measurement.instructions_of(Measurement::OTHER), Some(70));
        assert_eq!(measurement.instructions_of("read"), None);
    }

    #[test]
    fn compares_a_count_with_a_percent_of_the_total() {
        let measurement = Measurement::new(BTreeMap::new(), 250).unwrap();
        assert!(!measurement.is_at_least_percent_of_total(4, 2));
        assert!(measurement.is_at_least_percent_of_total(5, 2));
    }

    #[test]
    fn refuses_stage_rows_that_add_up_to_more_than_the_whole_run() {
        let stages = BTreeMap::from([("check".to_string(), 1_000), ("lint".to_string(), 501)]);
        let excess = Measurement::new(stages, 1_500).unwrap_err();
        assert_eq!(
            excess.to_string(),
            "the stage rows add up to 1,501 instructions, more than the 1,500 of the whole run, \
             so two rows count the same work: `check` 1,000, `lint` 501"
        );
    }

    #[test]
    fn accepts_stage_rows_that_add_up_to_the_whole_run() {
        let stages = BTreeMap::from([("check".to_string(), 1_000), ("lint".to_string(), 500)]);
        let measurement = Measurement::new(stages, 1_500).unwrap();
        assert_eq!(measurement.instructions_of(Measurement::OTHER), Some(0));
    }
}
