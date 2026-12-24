use super::rule_host::RuleHost;
use crate::diagnostic::Diagnostic;
use crate::expand::RuleEntry;
use crate::reader::{Form, Symbol};
use crate::source::Span;

pub struct RuleNames {
    run_alone: Vec<Form>,
    run_over_source: Vec<Form>,
}

impl RuleNames {
    pub fn new(mut rules: Vec<Form>, run_over_source: Vec<Form>) -> Self {
        rules.retain(|rule| !Self::lists(&run_over_source, rule));
        Self {
            run_alone: rules,
            run_over_source,
        }
    }

    pub fn listed(host: &mut RuleHost<'_>, span: Span) -> Result<Self, Diagnostic> {
        Ok(Self::new(
            host.listed_names(RuleEntry::Names, span)?,
            host.listed_names(RuleEntry::SourceRules, span)?,
        ))
    }

    pub fn run_alone(&self) -> &[Form] {
        &self.run_alone
    }

    pub fn run_over_source(&self) -> &[Form] {
        &self.run_over_source
    }

    fn lists(rules: &[Form], rule: &Form) -> bool {
        rules
            .iter()
            .any(|listed| Self::name(listed) == Self::name(rule))
    }

    fn name(rule: &Form) -> Option<&str> {
        rule.as_symbol().map(Symbol::name)
    }
}
