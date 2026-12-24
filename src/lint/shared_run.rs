use super::rule_call::RuleCall;
use super::rule_run::RuleRun;
use crate::expand::RuleEntry;
use crate::interpret::Value;
use crate::reader::Form;
use crate::source::Span;

pub struct SharedRun<'r> {
    pub rules: &'r [Form],
    pub entry: RuleEntry,
    pub table: Value,
    pub span: Span,
}

impl SharedRun<'_> {
    pub fn call(&self) -> RuleCall {
        RuleCall {
            entry: self.entry,
            arguments: vec![self.table.clone()],
            span: self.span,
        }
    }

    pub fn runs_alone(&self) -> impl Iterator<Item = RuleRun> {
        self.rules.iter().map(|rule| RuleRun {
            rule: rule.clone(),
            call: RuleCall {
                entry: RuleEntry::Check,
                arguments: vec![Value::Form(rule.clone()), self.table.clone()],
                span: self.span,
            },
        })
    }
}
