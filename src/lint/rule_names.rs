use super::rule_host::RuleHost;
use crate::diagnostic::Diagnostic;
use crate::expand::RuleEntry;
use crate::reader::{Form, Symbol};
use crate::source::Span;

pub struct RuleNames {
    definition: Vec<Form>,
    module: Vec<Form>,
    source: Vec<Form>,
}

impl RuleNames {
    pub fn new(rules: Vec<Form>, definition: Vec<Form>, source: Vec<Form>) -> Self {
        let module = rules
            .into_iter()
            .filter(|rule| !Self::lists(&definition, rule) && !Self::lists(&source, rule))
            .collect();
        Self {
            definition,
            module,
            source,
        }
    }

    pub fn listed(host: &mut RuleHost<'_>, span: Span) -> Result<Self, Diagnostic> {
        Ok(Self::new(
            host.listed_names(RuleEntry::Names, span)?,
            host.listed_names(RuleEntry::DefinitionRules, span)?,
            host.listed_names(RuleEntry::SourceRules, span)?,
        ))
    }

    pub fn of_definitions(&self) -> &[Form] {
        &self.definition
    }

    pub fn of_modules(&self) -> &[Form] {
        &self.module
    }

    pub fn of_sources(&self) -> &[Form] {
        &self.source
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
