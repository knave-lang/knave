use super::body_facts::BodyFacts;
use super::loan_names::LoanNames;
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

    pub fn line_of(&self, access: &str) -> String {
        self.read_main(|facts, names| {
            (facts.accesses_with_every_live_loan().iter())
                .map(|found| found.written(names))
                .find(|line| line.contains(access))
                .unwrap_or_else(|| panic!("the walk has an access with `{access}`"))
        })
    }

    pub fn read_main<R>(&self, read: impl FnOnce(&BodyFacts<'_>, &LoanNames<'_>) -> R) -> R {
        let rules = WalkRules::of_temporaries(self.source.program());
        self.source.walk_main(&rules, read)
    }
}
