use std::rc::Rc;

use super::rule_call::RuleCall;
use super::rule_names::RuleNames;
use super::rule_run::RuleRun;
use crate::expand::RuleEntry;
use crate::interpret::Value;
use crate::reader::Form;
use crate::source::Span;

pub struct RuleTarget {
    entry: RuleEntry,
    table: Value,
    source: Option<Value>,
    name: Rc<str>,
    span: Span,
}

impl RuleTarget {
    pub fn for_definition(table: Value, name: Rc<str>, span: Span) -> Self {
        Self {
            entry: RuleEntry::Check,
            table,
            source: None,
            name,
            span,
        }
    }

    pub fn for_module(table: Value, name: Rc<str>, span: Span) -> Self {
        Self {
            entry: RuleEntry::CheckModule,
            table,
            source: None,
            name,
            span,
        }
    }

    pub fn with_source(self, source: Option<Value>) -> Self {
        Self { source, ..self }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn span(&self) -> Span {
        self.span
    }

    pub fn runs(&self, rules: &RuleNames, step_limit: u64) -> Vec<RuleRun> {
        rules
            .run_alone()
            .iter()
            .map(|rule| self.run_alone(rule, step_limit))
            .chain(self.run_over_source(rules.run_over_source(), step_limit))
            .collect()
    }

    fn run_alone(&self, rule: &Form, step_limit: u64) -> RuleRun {
        RuleRun {
            rules: vec![rule.clone()],
            call: RuleCall {
                entry: self.entry,
                arguments: vec![Value::Form(rule.clone()), self.table.clone()],
                span: self.span,
                step_limit,
            },
        }
    }

    fn run_over_source(&self, rules: &[Form], step_limit_per_rule: u64) -> Option<RuleRun> {
        let source = self.source.clone()?;
        Some(RuleRun {
            rules: rules.to_vec(),
            call: RuleCall {
                entry: RuleEntry::CheckSource,
                arguments: vec![source],
                span: self.span,
                step_limit: step_limit_per_rule * rules.len() as u64,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::RuleTarget;
    use crate::expand::RuleEntry;
    use crate::interpret::Value;
    use crate::lint::rule_names::RuleNames;
    use crate::lint::rule_run::RuleRun;
    use crate::lint::spanned_forms::SpannedForms;
    use crate::reader::Form;
    use crate::source::{SourceId, Span};

    struct RunFixture;

    impl RunFixture {
        const STEP_LIMIT: u64 = 100;

        fn span() -> Span {
            Span::new(SourceId::new(0), 0..0)
        }

        fn names(names: &[&str]) -> Vec<Form> {
            names
                .iter()
                .map(|name| SpannedForms::symbol(name, Self::span()))
                .collect()
        }

        fn runs(source: Option<Value>) -> Vec<RuleRun> {
            let rules = RuleNames::new(
                Self::names(&["unused-import", "nesting-depth", "function-lines"]),
                Self::names(&["nesting-depth", "function-lines"]),
            );
            RuleTarget::for_module(Value::Unit, "shop".into(), Self::span())
                .with_source(source)
                .runs(&rules, Self::STEP_LIMIT)
        }

        fn rules_of(run: &RuleRun) -> Vec<String> {
            run.rules.iter().map(Form::to_string).collect()
        }
    }

    #[test]
    fn the_source_rules_share_one_run_with_the_limit_of_each() {
        let runs = RunFixture::runs(Some(Value::Unit));
        assert_eq!(runs.len(), 2);
        assert_eq!(
            RunFixture::rules_of(&runs[1]),
            ["nesting-depth", "function-lines"]
        );
        assert_eq!(runs[1].call.entry, RuleEntry::CheckSource);
        assert_eq!(runs[1].call.step_limit, 2 * RunFixture::STEP_LIMIT);
    }

    #[test]
    fn a_target_without_a_source_runs_no_source_rule() {
        let runs = RunFixture::runs(None);
        assert_eq!(runs.len(), 1);
        assert_eq!(RunFixture::rules_of(&runs[0]), ["unused-import"]);
        assert_eq!(runs[0].call.entry, RuleEntry::CheckModule);
        assert_eq!(runs[0].call.step_limit, RunFixture::STEP_LIMIT);
    }
}
