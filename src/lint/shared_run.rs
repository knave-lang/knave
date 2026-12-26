use super::rule_call::RuleCall;
use super::rule_group::RuleGroup;
use super::rule_run::RuleRun;
use crate::expand::RuleEntry;

pub struct SharedRun<'r> {
    entry: RuleEntry,
    group: RuleGroup<'r>,
}

impl<'r> SharedRun<'r> {
    pub fn over_definition(group: RuleGroup<'r>) -> Self {
        Self {
            entry: RuleEntry::CheckDefinition,
            group,
        }
    }

    pub fn over_source(group: RuleGroup<'r>) -> Self {
        Self {
            entry: RuleEntry::CheckSource,
            group,
        }
    }

    pub fn call(&self) -> RuleCall {
        self.group.run_together(self.entry)
    }

    pub fn runs_alone(&self) -> Vec<RuleRun> {
        self.group.runs_alone(RuleEntry::Check)
    }
}
