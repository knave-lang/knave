use super::rule_call::RuleCall;
use super::rule_group::RuleGroup;
use super::rule_run::RuleRun;
use crate::expand::RuleEntry;

pub struct SharedRun<'r> {
    pub entry: RuleEntry,
    pub group: RuleGroup<'r>,
}

impl SharedRun<'_> {
    pub fn call(&self) -> RuleCall {
        self.group.run_together(self.entry)
    }

    pub fn runs_alone(&self) -> Vec<RuleRun> {
        self.group.runs_alone(RuleEntry::Check)
    }
}
