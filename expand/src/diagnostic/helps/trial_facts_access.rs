use super::TrialFacts;
use crate::diagnostic::Diagnostic;

pub struct TrialFactsAccess;

impl TrialFactsAccess {
    pub fn recorded_on(mut diagnostic: Diagnostic, facts: TrialFacts) -> Diagnostic {
        diagnostic.report.trial_facts = facts;
        diagnostic
    }

    pub fn of(diagnostic: &Diagnostic) -> &TrialFacts {
        &diagnostic.report.trial_facts
    }
}
