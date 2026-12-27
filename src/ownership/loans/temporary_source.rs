use super::body_facts::BodyFacts;
use super::loan_source::LoanSource;
use super::walk_rules::WalkRules;

pub struct TemporarySource {
    source: LoanSource,
}

impl TemporarySource {
    pub fn new(text: &str) -> Self {
        Self {
            source: LoanSource::new(text),
        }
    }

    pub fn read_main<R>(&self, read: impl FnOnce(&BodyFacts<'_>) -> R) -> R {
        let rules = WalkRules::of_temporaries(self.source.program());
        self.source.walk_main(&rules, read)
    }
}
