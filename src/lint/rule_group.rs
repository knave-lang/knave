use super::rule_call::RuleCall;
use super::rule_run::RuleRun;
use crate::expand::RuleEntry;
use crate::interpret::Value;
use crate::reader::Form;
use crate::source::Span;

pub struct RuleGroup<'r> {
    rules: &'r [Form],
    table: Value,
    span: Span,
}

impl<'r> RuleGroup<'r> {
    pub fn new(rules: &'r [Form], table: Value, span: Span) -> Self {
        Self { rules, table, span }
    }

    pub fn run_together(&self, entry: RuleEntry) -> RuleCall {
        RuleCall {
            entry,
            arguments: vec![self.table.clone()],
            span: self.span,
        }
    }

    pub fn runs_alone(&self, entry: RuleEntry) -> Vec<RuleRun> {
        self.rules
            .iter()
            .map(|rule| self.run_alone(entry, rule))
            .collect()
    }

    fn run_alone(&self, entry: RuleEntry, rule: &Form) -> RuleRun {
        RuleRun {
            rule: rule.clone(),
            call: RuleCall {
                entry,
                arguments: vec![Value::Form(rule.clone()), self.table.clone()],
                span: self.span,
            },
        }
    }
}
