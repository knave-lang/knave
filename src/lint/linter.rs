use super::binder_origins::BinderOrigins;
use super::bound_names::BoundNames;
use super::definition_reach::DefinitionReach;
use super::linted_module::LintedModule;
use super::linted_modules::LintedModules;
use super::module_findings::ModuleFindings;
use super::module_table::ModuleTable;
use super::problems::LintProblems;
use super::read_back_definition::ReadBackDefinition;
use super::rule_failure::RuleFailure;
use super::rule_host::{ProgramFacts, RuleHost};
use super::rule_program::RuleProgram;
use super::rule_target::RuleTarget;
use super::test_only_exports::TestOnlyExports;
use super::written_forms::WrittenForms;
use crate::core::BindingId;
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::expand::{Program, RuleEntry};
use crate::interpret::{ListNesting, StepBudget, Warnings};
use crate::reader::Form;
use crate::source::{SourceMap, Span};

pub struct Linter<'p> {
    program: &'p Program,
    sources: &'p SourceMap,
    linted: LintedModules<'p>,
    test_only: Option<&'p TestOnlyExports<'p>>,
    step_limit: u64,
}

impl<'p> Linter<'p> {
    pub fn new(program: &'p Program, sources: &'p SourceMap) -> Self {
        Self {
            program,
            sources,
            linted: LintedModules::of_project(program),
            test_only: None,
            step_limit: StepBudget::DEFAULT_LIMIT,
        }
    }

    pub fn with_test_only(self, test_only: Option<&'p TestOnlyExports<'p>>) -> Self {
        Self { test_only, ..self }
    }

    #[cfg(test)]
    pub fn over_prelude(program: &'p Program, sources: &'p SourceMap) -> Self {
        Self {
            linted: LintedModules::of_prelude(program),
            ..Self::new(program, sources)
        }
    }

    #[cfg(test)]
    pub fn with_step_limit(self, step_limit: u64) -> Self {
        Self { step_limit, ..self }
    }

    #[inline(never)]
    pub fn lint(&self, rules: &mut RuleProgram) -> Result<Diagnostics, RuleFailure> {
        let mut read_back =
            rules.read_back(&self.program.bindings, BinderOrigins::of(self.program));
        let modules: Vec<LintedModule<'_>> = self
            .linted
            .iter()
            .map(|module| LintedModule::new(module, read_back.definitions(std::iter::once(module))))
            .collect();
        let names = read_back.into_names();
        let rules = &*rules;
        let mut host = RuleHost::new(rules, self.facts(&names));
        let findings = ModuleFindings {
            reach: self.reach(rules, &mut host)?,
            test_only: self.test_only,
        };
        let table = ModuleTable::new(self.program, self.sources, findings);
        for linted in modules {
            let written = self
                .written_forms(&mut host, &linted)
                .map_err(|failure| rules.failure(failure, self.sources))?;
            let target = table
                .target(&linted, written)
                .map_err(|failure| RuleFailure::of(failure, self.sources))?;
            for definition in linted.into_definitions() {
                self.check_definition(rules, &mut host, definition)?;
            }
            self.check_target(rules, &mut host, target)?;
        }
        Ok(host.into_warnings())
    }

    fn reach(
        &self,
        rules: &RuleProgram,
        host: &mut RuleHost<'_>,
    ) -> Result<DefinitionReach, RuleFailure> {
        DefinitionReach::of(self.program, &self.linted, &mut |binding, span| {
            self.is_kept(host, binding, span)
                .map_err(|failure| rules.failure(failure, self.sources))
        })
    }

    fn is_kept(
        &self,
        host: &mut RuleHost<'_>,
        binding: BindingId,
        span: Span,
    ) -> Result<bool, Diagnostic> {
        let name = self.program.bindings.get(binding).name();
        host.is_kept(name, span, self.step_limit)
    }

    fn facts<'n>(&'n self, names: &'n BoundNames) -> ProgramFacts<'n> {
        ProgramFacts {
            names,
            bindings: &self.program.bindings,
            origins: self.program.call_origins.as_ref(),
            sources: self.sources,
        }
    }

    fn written_forms(
        &self,
        host: &mut RuleHost<'_>,
        linted: &LintedModule<'_>,
    ) -> Result<Vec<Form>, Diagnostic> {
        let readers = host.listed_names(RuleEntry::SourceRules, linted.span())?;
        if readers.is_empty() {
            return Ok(Vec::new());
        }
        Ok(WrittenForms::of(linted.module(), self.sources))
    }

    fn check_definition(
        &self,
        rules: &RuleProgram,
        host: &mut RuleHost<'_>,
        definition: ReadBackDefinition,
    ) -> Result<(), RuleFailure> {
        let span = definition.form.span();
        let table = ListNesting::form_list(definition.table.into_entries(), span)
            .map_err(|deep| RuleFailure::of(deep.at(span), self.sources))?;
        let target = RuleTarget::for_definition(table, definition.name, span);
        self.check_target(rules, host, target)
    }

    fn check_target(
        &self,
        rules: &RuleProgram,
        host: &mut RuleHost<'_>,
        target: RuleTarget,
    ) -> Result<(), RuleFailure> {
        let skipped = self
            .skipped_rules(rules, host, &target)
            .map_err(|failure| rules.failure(failure, self.sources))?;
        if !skipped.is_empty() {
            let warning = LintProblems::rule_skipped(&skipped, target.name(), target.span());
            host.report_warning(warning);
        }
        Ok(())
    }

    fn skipped_rules(
        &self,
        rules: &RuleProgram,
        host: &mut RuleHost<'_>,
        target: &RuleTarget,
    ) -> Result<Vec<String>, Diagnostic> {
        let mut skipped = Vec::new();
        for rule in host.listed_names(RuleEntry::Names, target.span())? {
            let call = target.call(rule.clone(), rules.entries(), self.step_limit);
            match host.check_rule(call) {
                Ok(()) => {}
                Err(failure) if RuleHost::passed_budget(&failure) => skipped.push(rule.to_string()),
                Err(failure) => return Err(failure),
            }
        }
        Ok(skipped)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::Linter;
    use crate::diagnostic::{Diagnostic, DiagnosticRenderer, Diagnostics};
    use crate::interpret::StepBudget;
    use crate::lint::binder_origins::BinderOrigins;
    use crate::lint::expanded_source::ExpandedSource;
    use crate::lint::linted_modules::LintedModules;
    use crate::lint::rule_host::RuleHost;
    use crate::lint::rule_program::RuleProgram;
    use crate::modules::{EmbeddedModules, PublicPrelude};

    struct LinterFixture;

    impl LinterFixture {
        const TINY_STEP_LIMIT: u64 = 10;
        const CHAIN_LENGTH: usize = 40;
        const CHAIN_STEP_LIMIT: u64 = 5_000;
        const ONE_STEP: u64 = 1;

        fn is_helper_kept(step_limit: u64) -> Result<bool, Diagnostic> {
            let source = ExpandedSource::expand("(defn helper () 1)\n(defn main () (println 1))");
            let program = source.program();
            let mut rules = RuleProgram::of_built_prelude();
            let names = rules
                .read_back(&program.bindings, BinderOrigins::of(program))
                .into_names();
            let linter = Linter::new(program, source.sources()).with_step_limit(step_limit);
            let mut host = RuleHost::new(&rules, linter.facts(&names));
            let helper = program
                .bindings
                .ids()
                .find(|binding| program.bindings.get(*binding).name() == "helper")
                .expect("the program defines helper");
            let span = program
                .bindings
                .get(helper)
                .span()
                .expect("helper is written");
            linter.is_kept(&mut host, helper, span)
        }

        fn lint_prelude(
            source: &ExpandedSource,
            rules: &mut RuleProgram,
            step_limit: u64,
        ) -> Diagnostics {
            Linter::over_prelude(source.program(), source.sources())
                .with_step_limit(step_limit)
                .lint(rules)
                .expect("the lint rules run")
        }

        fn prelude_programs() -> Vec<ExpandedSource> {
            let main = ExpandedSource::expand("(defn main ())");
            let loaded: Vec<&str> = main
                .program()
                .modules
                .iter()
                .map(|module| module.path.as_str())
                .collect();
            let tools: Vec<ExpandedSource> = PublicPrelude::paths()
                .iter()
                .filter(|path| !loaded.contains(&path.as_str()))
                .map(|path| ExpandedSource::expand(&format!("(use {path})")))
                .collect();
            std::iter::once(main).chain(tools).collect()
        }

        fn linted_paths(programs: &[ExpandedSource]) -> BTreeSet<String> {
            let mut paths = BTreeSet::new();
            for source in programs {
                let linted = LintedModules::of_prelude(source.program());
                paths.extend(linted.iter().map(|module| module.path.as_str().to_string()));
            }
            paths
        }

        fn written_atoms(text: &str) -> Vec<String> {
            let source = ExpandedSource::expand(text);
            let mut rules = RuleProgram::of_source_rules("written-atoms");
            Linter::new(source.program(), source.sources())
                .lint(&mut rules)
                .expect("the lint rules run")
                .in_source_order()
                .into_iter()
                .map(|warning| warning.title().to_string())
                .collect()
        }

        fn embedded_paths() -> BTreeSet<String> {
            EmbeddedModules::paths().map(String::from).collect()
        }

        fn prelude_warnings(programs: &[ExpandedSource]) -> String {
            let mut rules = RuleProgram::of_built_prelude();
            let rendered: BTreeSet<String> = programs
                .iter()
                .flat_map(|source| Self::rendered_prelude_warnings(source, &mut rules))
                .collect();
            rendered.into_iter().collect::<Vec<_>>().join("\n")
        }

        fn rendered_prelude_warnings(
            source: &ExpandedSource,
            rules: &mut RuleProgram,
        ) -> Vec<String> {
            let warnings = Self::lint_prelude(source, rules, StepBudget::DEFAULT_LIMIT);
            let renderer = DiagnosticRenderer::plain(source.sources());
            warnings
                .in_source_order()
                .into_iter()
                .map(|warning| renderer.render(warning))
                .collect()
        }

        fn short_definition_and_long_chain() -> ExpandedSource {
            let locals: String = (1..=Self::CHAIN_LENGTH)
                .map(|index| format!(" (local v{index} (+ v{} 1))", index - 1))
                .collect();
            ExpandedSource::expand(&format!(
                "(export area chain)\n(defn area (width) (let (unused 1) width))\n\
                 (def chain (fn (v0){locals} v{}))",
                Self::CHAIN_LENGTH
            ))
        }
    }

    #[test]
    fn an_unread_local_is_reported() {
        let source =
            ExpandedSource::expand("(export area)\n(defn area (width) (let (unused 1) width))");
        assert_eq!(source.warning_titles(), vec!["`unused` is never read"]);
    }

    #[test]
    fn a_read_local_is_not_reported() {
        let source = ExpandedSource::expand(
            "(export area)\n(defn area (width) (let (used 1) (+ used width)))",
        );
        assert!(source.warning_titles().is_empty());
    }

    #[test]
    fn a_read_in_a_closure_counts() {
        let source = ExpandedSource::expand(
            "(export scaled)\n(defn scaled (numbers) (let (offset 1) (map (iter numbers) (fn (number) (* number offset)))))",
        );
        assert!(source.warning_titles().is_empty());
    }

    #[test]
    fn a_local_of_a_macro_is_not_reported() {
        let source = ExpandedSource::expand(
            "(export area)\n(defrule with-scratch ((body) (let (scratch 0) body)))\n(defn area (width) (with-scratch width))",
        );
        assert!(source.warning_titles().is_empty());
    }

    #[test]
    fn a_rule_reads_a_macro_call_as_written() {
        assert_eq!(
            LinterFixture::written_atoms("(defn area (width) (when true (println width)))"),
            ["defn", "area", "width", "when", "true", "println", "width"]
        );
    }

    #[test]
    fn a_rule_reads_the_source_of_a_module_that_holds_only_a_macro() {
        assert_eq!(
            LinterFixture::written_atoms("(defrule one (() 1))"),
            ["defrule", "one", "1"]
        );
    }

    #[test]
    fn a_rule_past_its_budget_is_reported_as_skipped() {
        let source =
            ExpandedSource::expand("(export area)\n(defn area (width) (let (unused 1) width))");
        let titles = source.warning_titles_within(LinterFixture::TINY_STEP_LIMIT);
        assert_eq!(
            source.warning_codes_within(LinterFixture::TINY_STEP_LIMIT),
            vec!["L0805", "L0805"]
        );
        assert!(titles[0].ends_with("not checked in `area`"), "{titles:?}");
        assert!(
            titles[1].ends_with("not checked in `fixture`"),
            "{titles:?}"
        );
    }

    #[test]
    fn a_rule_skipped_on_a_module_without_a_first_form_is_reported_at_its_start() {
        let source = ExpandedSource::expand("(defrule one (() 1))");
        let mut rules = RuleProgram::of_built_prelude();
        let warnings = Linter::new(source.program(), source.sources())
            .with_step_limit(LinterFixture::TINY_STEP_LIMIT)
            .lint(&mut rules)
            .expect("the lint rules run");
        let places: Vec<String> = warnings
            .in_source_order()
            .into_iter()
            .map(|warning| source.sources().locations().named(warning.primary().span()))
            .collect();
        assert_eq!(places, ["fixture:1:1"]);
    }

    #[test]
    fn a_rule_skipped_on_one_definition_still_reports_on_another() {
        let source = LinterFixture::short_definition_and_long_chain();
        assert_eq!(
            source.warning_codes_within(LinterFixture::CHAIN_STEP_LIMIT),
            vec!["L0801", "L0805"]
        );
    }

    #[test]
    fn a_prelude_module_is_not_linted() {
        let source = ExpandedSource::expand("(defn main ())");
        let titles = source.warning_titles_within(LinterFixture::TINY_STEP_LIMIT);
        assert_eq!(
            source.warning_codes_within(LinterFixture::TINY_STEP_LIMIT),
            vec!["L0805", "L0805"]
        );
        assert!(titles[0].ends_with("in `main`"), "{titles:?}");
        assert!(titles[1].ends_with("in `fixture`"), "{titles:?}");
    }

    #[test]
    fn only_the_prelude_is_linted_over_the_prelude() {
        let source = ExpandedSource::expand("(defn main ())");
        let mut rules = RuleProgram::of_built_prelude();
        let warnings =
            LinterFixture::lint_prelude(&source, &mut rules, LinterFixture::TINY_STEP_LIMIT);
        let spans: Vec<_> = warnings
            .in_source_order()
            .into_iter()
            .map(|warning| warning.primary().span())
            .collect();
        assert!(!spans.is_empty());
        assert!(spans.iter().all(|span| !source.is_in_entry(*span)));
    }

    #[test]
    fn the_prelude_lints_clean() {
        let programs = LinterFixture::prelude_programs();
        let linted = LinterFixture::linted_paths(&programs);
        let embedded = LinterFixture::embedded_paths();
        let unmatched: Vec<&String> = linted.symmetric_difference(&embedded).collect();
        assert!(
            unmatched.is_empty(),
            "linted or embedded, not both: {unmatched:?}"
        );
        let warnings = LinterFixture::prelude_warnings(&programs);
        assert!(warnings.is_empty(), "the prelude prints lints:\n{warnings}");
    }

    #[test]
    fn a_kept_test_past_its_step_limit_keeps_the_definition() {
        assert!(matches!(
            LinterFixture::is_helper_kept(LinterFixture::ONE_STEP),
            Ok(true)
        ));
    }

    #[test]
    fn a_kept_test_within_its_step_limit_gives_its_own_answer() {
        assert!(matches!(
            LinterFixture::is_helper_kept(StepBudget::DEFAULT_LIMIT),
            Ok(false)
        ));
    }
}
