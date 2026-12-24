use std::rc::Rc;

use super::rule_group::RuleGroup;
use super::rule_names::RuleNames;
use super::rule_run::RuleRun;
use super::shared_run::SharedRun;
use super::target_tables::TargetTables;
use crate::expand::RuleEntry;
use crate::interpret::Value;
use crate::reader::Form;
use crate::source::Span;

pub struct RuleTarget {
    tables: TargetTables,
    name: Rc<str>,
    span: Span,
}

impl RuleTarget {
    pub fn new(tables: TargetTables, name: Rc<str>, span: Span) -> Self {
        Self { tables, name, span }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn span(&self) -> Span {
        self.span
    }

    pub fn runs_alone(&self, rules: &RuleNames) -> Vec<RuleRun> {
        match &self.tables {
            TargetTables::Definition(_) => Vec::new(),
            TargetTables::Module { facts, .. } => self
                .group(rules.of_modules(), facts)
                .runs_alone(RuleEntry::CheckModule),
        }
    }

    pub fn shared_run<'r>(&self, rules: &'r RuleNames) -> Option<SharedRun<'r>> {
        match &self.tables {
            TargetTables::Definition(table) => Some(SharedRun {
                entry: RuleEntry::CheckDefinition,
                group: self.group(rules.of_definitions(), table),
            }),
            TargetTables::Module { source, .. } => Some(SharedRun {
                entry: RuleEntry::CheckSource,
                group: self.group(rules.of_sources(), source.as_ref()?),
            }),
        }
    }

    fn group<'r>(&self, rules: &'r [Form], table: &Value) -> RuleGroup<'r> {
        RuleGroup {
            rules,
            table: table.clone(),
            span: self.span,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{RuleTarget, TargetTables};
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
                Self::names(&["unused-binding", "unused-import", "nesting-depth"]),
                Self::names(&["unused-binding"]),
                Self::names(&["nesting-depth"]),
            )
        }

        fn definition() -> RuleTarget {
            let tables = TargetTables::Definition(Value::Unit);
            RuleTarget::new(tables, "price".into(), Self::span())
        }

        fn module(source: Option<Value>) -> RuleTarget {
            let facts = Value::Unit;
            let tables = TargetTables::Module { facts, source };
            RuleTarget::new(tables, "shop".into(), Self::span())
        }

        fn described(runs: impl IntoIterator<Item = RuleRun>) -> Vec<(String, RuleEntry)> {
            runs.into_iter()
                .map(|run| (run.rule.to_string(), run.call.entry))
                .collect()
        }
    }

    #[test]
    fn the_rules_of_a_definition_share_one_run_and_can_each_run_alone() {
        let rules = RunFixture::rules();
        let definition = RunFixture::definition();
        let shared = definition
            .shared_run(&rules)
            .expect("a definition has a table");
        assert_eq!(shared.call().entry, RuleEntry::CheckDefinition);
        assert_eq!(
            RunFixture::described(shared.runs_alone()),
            [("unused-binding".into(), RuleEntry::Check)]
        );
        assert!(definition.runs_alone(&rules).is_empty());
    }

    #[test]
    fn the_source_rules_share_one_run_and_can_each_run_alone() {
        let rules = RunFixture::rules();
        let module = RunFixture::module(Some(Value::Unit));
        let shared = module.shared_run(&rules).expect("the module has a source");
        assert_eq!(shared.call().entry, RuleEntry::CheckSource);
        assert_eq!(
            RunFixture::described(shared.runs_alone()),
            [("nesting-depth".into(), RuleEntry::Check)]
        );
    }

    #[test]
    fn a_module_without_a_source_runs_only_the_rules_of_its_facts() {
        let rules = RunFixture::rules();
        let module = RunFixture::module(None);
        assert!(module.shared_run(&rules).is_none());
        assert_eq!(
            RunFixture::described(module.runs_alone(&rules)),
            [("unused-import".into(), RuleEntry::CheckModule)]
        );
    }
}
