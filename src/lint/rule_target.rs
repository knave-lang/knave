use std::rc::Rc;

use super::rule_call::RuleCall;
use super::rule_names::RuleNames;
use super::rule_run::RuleRun;
use super::shared_run::SharedRun;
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

    pub fn runs_alone(&self, rules: &RuleNames) -> Vec<RuleRun> {
        rules
            .run_alone()
            .iter()
            .map(|rule| self.run_alone(rule))
            .collect()
    }

    fn run_alone(&self, rule: &Form) -> RuleRun {
        RuleRun {
            rule: rule.clone(),
            call: RuleCall {
                entry: self.entry,
                arguments: vec![Value::Form(rule.clone()), self.table.clone()],
                span: self.span,
            },
        }
    }

    pub fn shared_run<'r>(&self, rules: &'r RuleNames) -> Option<SharedRun<'r>> {
        Some(SharedRun {
            rules: rules.run_over_source(),
            entry: RuleEntry::CheckSource,
            table: self.source.clone()?,
            span: self.span,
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
        fn span() -> Span {
            Span::new(SourceId::new(0), 0..0)
        }

        fn names(names: &[&str]) -> Vec<Form> {
            names
                .iter()
                .map(|name| SpannedForms::symbol(name, Self::span()))
                .collect()
        }

        fn rules() -> RuleNames {
            RuleNames::new(
                Self::names(&["unused-import", "nesting-depth", "function-lines"]),
                Self::names(&["nesting-depth", "function-lines"]),
            )
        }

        fn module() -> RuleTarget {
            RuleTarget::for_module(Value::Unit, "shop".into(), Self::span())
        }

        fn described(runs: impl IntoIterator<Item = RuleRun>) -> Vec<(String, RuleEntry)> {
            runs.into_iter()
                .map(|run| (run.rule.to_string(), run.call.entry))
                .collect()
        }
    }

    #[test]
    fn the_source_rules_share_one_run_and_can_each_run_alone() {
        let rules = RunFixture::rules();
        let module = RunFixture::module().with_source(Some(Value::Unit));
        let shared = module.shared_run(&rules).expect("the module has a source");
        assert_eq!(shared.call().entry, RuleEntry::CheckSource);
        assert_eq!(
            RunFixture::described(shared.runs_alone()),
            [
                ("nesting-depth".into(), RuleEntry::Check),
                ("function-lines".into(), RuleEntry::Check)
            ]
        );
    }

    #[test]
    fn a_target_without_a_source_runs_no_source_rule() {
        let rules = RunFixture::rules();
        let module = RunFixture::module();
        assert!(module.shared_run(&rules).is_none());
        assert_eq!(
            RunFixture::described(module.runs_alone(&rules)),
            [("unused-import".into(), RuleEntry::CheckModule)]
        );
    }
}
