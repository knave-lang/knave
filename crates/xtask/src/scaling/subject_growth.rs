use std::fmt;

use super::growth::Growth;
use super::values_by_size::ValuesBySize;
use crate::bench::GroupedCount;

#[derive(Debug, PartialEq, Eq)]
pub struct SubjectGrowth {
    program: &'static str,
    subject: String,
    growth: Growth,
}

impl SubjectGrowth {
    pub fn new(program: &'static str, subject: &str, growth: Growth) -> Self {
        Self {
            program,
            subject: subject.to_string(),
            growth,
        }
    }

    pub fn is_of(&self, program: &str, subject: &str) -> bool {
        self.program == program && self.subject == subject
    }

    pub fn reaches_limit(&self) -> bool {
        self.growth.reaches_limit()
    }

    pub fn cells(&self) -> Vec<String> {
        [self.program.to_string(), self.subject.clone()]
            .into_iter()
            .chain(self.counts())
            .chain([format!("{:.2}", self.growth.exponent())])
            .collect()
    }

    fn counts(&self) -> ValuesBySize<String> {
        self.growth
            .counts()
            .map(|count| GroupedCount::new(count).to_string())
    }
}

impl fmt::Display for SubjectGrowth {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "`{}` `{}`: {} (exponent {:.2})",
            self.program,
            self.subject,
            self.counts().join(" to "),
            self.growth.exponent()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct SubjectGrowthFixture;

    impl SubjectGrowthFixture {
        fn growth() -> SubjectGrowth {
            SubjectGrowth::new("call_chain", "emit", Growth::new([1_000, 2_000, 6_000]))
        }
    }

    #[test]
    fn describes_its_counts_and_its_exponent() {
        assert_eq!(
            SubjectGrowthFixture::growth().to_string(),
            "`call_chain` `emit`: 1,000 to 2,000 to 6,000 (exponent 2.00)"
        );
    }

    #[test]
    fn fills_a_table_row() {
        assert_eq!(
            SubjectGrowthFixture::growth().cells(),
            ["call_chain", "emit", "1,000", "2,000", "6,000", "2.00"]
        );
    }
}
