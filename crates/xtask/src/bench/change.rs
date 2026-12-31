use super::table::GroupedCount;

pub struct Change {
    before: u64,
    after: u64,
}

impl Change {
    pub const HUNDREDTHS_PER_PERCENT: u64 = 100;
    pub const WHOLE_PERCENT: u64 = 100;

    const PERCENT: f64 = 100.0;
    const WHOLE_HUNDREDTHS_OF_PERCENT: u64 = Self::WHOLE_PERCENT * Self::HUNDREDTHS_PER_PERCENT;

    pub fn new(before: u64, after: u64) -> Self {
        Self { before, after }
    }

    pub fn before(&self) -> u64 {
        self.before
    }

    pub fn counts(&self) -> [String; 2] {
        [
            GroupedCount::new(self.before).to_string(),
            GroupedCount::new(self.after).to_string(),
        ]
    }

    pub fn differs(&self) -> bool {
        self.before != self.after
    }

    pub fn difference(&self) -> f64 {
        self.after as f64 - self.before as f64
    }

    pub fn percent(&self) -> String {
        match self.ratio() {
            Some(percent) => format!("{percent:+.2}%"),
            None if self.after == 0 => "0.00%".to_string(),
            None => "new".to_string(),
        }
    }

    pub fn rises_more_than_hundredths_of_percent_of(&self, whole: u64, hundredths: u64) -> bool {
        self.rise() * u128::from(Self::WHOLE_HUNDREDTHS_OF_PERCENT)
            > u128::from(whole) * u128::from(hundredths)
    }

    fn rise(&self) -> u128 {
        u128::from(self.after.saturating_sub(self.before))
    }

    fn ratio(&self) -> Option<f64> {
        (self.before > 0).then(|| self.difference() / self.before as f64 * Self::PERCENT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn describes_a_change_from_zero() {
        assert_eq!(Change::new(0, 0).percent(), "0.00%");
        assert_eq!(Change::new(0, 5).percent(), "new");
        assert_eq!(Change::new(200, 100).percent(), "-50.00%");
    }

    #[test]
    fn a_rise_of_exactly_the_percent_does_not_exceed_it() {
        assert!(!Change::new(1_000, 1_010).rises_more_than_hundredths_of_percent_of(1_000, 100));
        assert!(Change::new(1_000, 1_011).rises_more_than_hundredths_of_percent_of(1_000, 100));
    }

    #[test]
    fn measures_a_rise_against_hundredths_of_a_percent_of_a_whole() {
        let whole = 1_000_000;
        assert!(!Change::new(0, 100).rises_more_than_hundredths_of_percent_of(whole, 1));
        assert!(Change::new(0, 101).rises_more_than_hundredths_of_percent_of(whole, 1));
    }

    #[test]
    fn a_fall_never_exceeds_the_percent() {
        assert!(!Change::new(1_000, 900).rises_more_than_hundredths_of_percent_of(1_000, 100));
    }
}
