use crate::ownership::loans::body_facts::BodyFacts;
use crate::ownership::loans::loan_conflict::LoanConflict;

pub struct CheckedBody<'w> {
    facts: BodyFacts<'w>,
    with_generic_results: Option<BodyFacts<'w>>,
}

impl<'w> CheckedBody<'w> {
    pub fn new(facts: BodyFacts<'w>, with_generic_results: Option<BodyFacts<'w>>) -> Self {
        Self {
            facts,
            with_generic_results,
        }
    }

    pub fn facts(&self) -> &BodyFacts<'w> {
        &self.facts
    }

    pub fn conflicts(&self) -> Vec<LoanConflict<'_>> {
        self.facts.conflicts()
    }

    pub fn conflicts_of_generic_results(&self) -> Vec<LoanConflict<'_>> {
        (self.with_generic_results.iter())
            .flat_map(BodyFacts::conflicts)
            .collect()
    }
}
