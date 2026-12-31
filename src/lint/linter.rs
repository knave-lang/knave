use super::binder_origins::BinderOrigins;
use super::bound_names::BoundNames;
use super::definition_reach::DefinitionReach;
use super::linted_module::LintedModule;
use super::linted_modules::LintedModules;
use super::module_findings::ModuleFindings;
use super::module_table::ModuleTable;
use super::read_back::ReadBack;
use super::read_back_definition::ReadBackDefinition;
use super::rule_failure::RuleFailure;
use super::rule_host::{ProgramFacts, RuleHost};
use super::rule_program::RuleProgram;
use super::rule_target::RuleTarget;
use super::target_checker::TargetChecker;
use super::target_tables::TargetTables;
use super::test_only_exports::TestOnlyExports;
use super::written_forms::WrittenForms;
use crate::core::BindingId;
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::expand::Program;
use crate::interpret::{ListNesting, StepBudget, Value};
use crate::reader::Form;
use crate::source::{SourceKind, SourceMap, Span};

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
        let modules = self.read_back_modules(&mut read_back);
        let names = read_back.into_names();
        let rules = &*rules;
        let mut host = RuleHost::new(rules, self.facts(&names));
        let findings = ModuleFindings {
            reach: self.reach(rules, &mut host)?,
            test_only: self.test_only,
        };
        let table = ModuleTable::new(self.program, self.sources, findings);
        let written = modules.into_iter().filter(|linted| self.is_written(linted));
        for mut linted in written {
            let mut checker = self.checker(rules, &mut host, &linted)?;
            self.check_definitions(rules, &mut checker, linted.take_definitions())?;
            let target = self.module_target(&table, &linted, &checker)?;
            self.check(rules, &mut checker, &target)?;
        }
        Ok(host.into_warnings())
    }

    fn read_back_modules(&self, read_back: &mut ReadBack<'_>) -> Vec<LintedModule<'p>> {
        self.linted
            .iter()
            .map(|module| LintedModule::new(module, read_back.definitions(std::iter::once(module))))
            .collect()
    }

    fn is_written(&self, linted: &LintedModule<'_>) -> bool {
        self.sources.file(linted.module().source).kind() != SourceKind::Generated
    }

    fn checker<'c, 'h>(
        &self,
        rules: &RuleProgram,
        host: &'c mut RuleHost<'h>,
        linted: &LintedModule<'_>,
    ) -> Result<TargetChecker<'c, 'h>, RuleFailure> {
        TargetChecker::new(host, linted.span(), self.step_limit)
            .map_err(|failure| rules.failure(failure, self.sources))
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
            origins: self.program.macro_calls.origins.as_ref(),
            sources: self.sources,
        }
    }

    fn check_definitions(
        &self,
        rules: &RuleProgram,
        checker: &mut TargetChecker<'_, '_>,
        definitions: Vec<ReadBackDefinition>,
    ) -> Result<(), RuleFailure> {
        for definition in definitions {
            self.check(rules, checker, &self.definition_target(definition)?)?;
        }
        Ok(())
    }

    fn module_target(
        &self,
        table: &ModuleTable<'_>,
        linted: &LintedModule<'_>,
        checker: &TargetChecker<'_, '_>,
    ) -> Result<RuleTarget, RuleFailure> {
        let source = checker
            .reads_source()
            .then(|| self.source_table(linted))
            .transpose()?;
        table
            .target(linted, source)
            .map_err(|failure| RuleFailure::of(failure, self.sources))
    }

    fn source_table(&self, linted: &LintedModule<'_>) -> Result<Value, RuleFailure> {
        let entries = WrittenForms::entries_of(linted.module(), self.sources);
        self.table(entries, linted.span())
    }

    fn definition_target(&self, definition: ReadBackDefinition) -> Result<RuleTarget, RuleFailure> {
        let span = definition.form.span();
        let table = self.table(definition.table.into_entries(), span)?;
        let tables = TargetTables::Definition(table);
        Ok(RuleTarget::new(tables, definition.name, span))
    }

    fn table(&self, entries: Vec<Form>, span: Span) -> Result<Value, RuleFailure> {
        ListNesting::form_list(entries, span)
            .map_err(|deep| RuleFailure::of(deep.at(span), self.sources))
    }

    fn check(
        &self,
        rules: &RuleProgram,
        checker: &mut TargetChecker<'_, '_>,
        target: &RuleTarget,
    ) -> Result<(), RuleFailure> {
        checker
            .check(target)
            .map_err(|failure| rules.failure(failure, self.sources))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use super::Linter;
    use crate::diagnostic::{Diagnostic, DiagnosticRenderer, Diagnostics};
    use crate::interpret::{StepBudget, Value};
    use crate::lint::binder_origins::BinderOrigins;
    use crate::lint::expanded_source::ExpandedSource;
    use crate::lint::linted_module::LintedModule;
    use crate::lint::linted_modules::LintedModules;
    use crate::lint::prelude_lints::PreludeLints;
    use crate::lint::rule_call::RuleCall;
    use crate::lint::rule_host::RuleHost;
    use crate::lint::rule_names::RuleNames;
    use crate::lint::rule_program::RuleProgram;
    use crate::lint::rule_target::RuleTarget;
    use crate::lint::target_tables::TargetTables;
    use crate::modules::{EmbeddedModules, PublicPrelude};

    struct SharedWarnings {
        together: BTreeSet<String>,
        alone: BTreeMap<String, BTreeSet<String>>,
    }

    impl SharedWarnings {
        fn of(source: &ExpandedSource) -> Self {
            let program = source.program();
            let mut rules = RuleProgram::of_built_prelude();
            let linter = Linter::new(program, source.sources());
            let mut read_back = rules.read_back(&program.bindings, BinderOrigins::of(program));
            let modules = linter.read_back_modules(&mut read_back);
            let names = read_back.into_names();
            let host = || RuleHost::new(&rules, linter.facts(&names));
            let mut warnings = Self {
                together: BTreeSet::new(),
                alone: BTreeMap::new(),
            };
            for module in modules {
                let listed = RuleNames::listed(&mut host(), module.span()).expect("the rules list");
                for target in Self::targets(&linter, module) {
                    warnings.add(&target, &listed, &host);
                }
            }
            warnings
        }

        fn targets(linter: &Linter<'_>, mut module: LintedModule<'_>) -> Vec<RuleTarget> {
            let source = linter.source_table(&module).expect("the source is a table");
            let tables = TargetTables::Module {
                facts: Value::Unit,
                source: Some(source),
            };
            let mut targets = vec![RuleTarget::new(tables, "fixture".into(), module.span())];
            targets.extend(module.take_definitions().into_iter().map(|definition| {
                linter
                    .definition_target(definition)
                    .expect("the definition is a table")
            }));
            targets
        }

        fn add<'h>(
            &mut self,
            target: &RuleTarget,
            listed: &RuleNames,
            host: &impl Fn() -> RuleHost<'h>,
        ) {
            let shared = target.shared_run(listed).expect("the target has a table");
            self.together.extend(Self::titles(host(), shared.call()));
            for run in shared.runs_alone() {
                let titles = Self::titles(host(), run.call);
                let rule = self.alone.entry(run.rule.to_string()).or_default();
                rule.extend(titles);
            }
        }

        fn titles(mut host: RuleHost<'_>, call: RuleCall) -> Vec<String> {
            host.check(call, StepBudget::DEFAULT_LIMIT)
                .expect("the rules run");
            host.into_warnings()
                .in_source_order()
                .into_iter()
                .map(|warning| warning.title().to_string())
                .collect()
        }

        fn silent_alone(&self) -> Vec<&String> {
            self.alone
                .iter()
                .filter(|(_, titles)| titles.is_empty())
                .map(|(rule, _)| rule)
                .collect()
        }

        fn reported_alone(&self) -> BTreeSet<String> {
            self.alone.values().flatten().cloned().collect()
        }
    }

    struct LinterFixture;

    impl LinterFixture {
        const TINY_STEP_LIMIT: u64 = 10;
        const CHAIN_LENGTH: usize = 40;
        const CHAIN_STEP_LIMIT: u64 = 5_000;
        const VALUE_COUNT: usize = 40;
        const VALUES_STEP_LIMIT: u64 = 38_000;
        const LOCALS_STEP_LIMIT: u64 = 11_700;
        const ONE_STEP: u64 = 1;
        const LINES_PAST_THE_LIMIT: usize = 20;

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
            let lints = PreludeLints::read();
            let rendered: BTreeSet<String> = programs
                .iter()
                .flat_map(|source| Self::rendered_prelude_warnings(source, &mut rules, &lints))
                .collect();
            rendered.into_iter().collect::<Vec<_>>().join("\n")
        }

        fn rendered_prelude_warnings(
            source: &ExpandedSource,
            rules: &mut RuleProgram,
            lints: &PreludeLints,
        ) -> Vec<String> {
            let warnings = Self::lint_prelude(source, rules, StepBudget::DEFAULT_LIMIT);
            let renderer = DiagnosticRenderer::plain(source.sources());
            warnings
                .in_source_order()
                .into_iter()
                .filter(|warning| !lints.allow(warning))
                .map(|warning| renderer.render(warning))
                .collect()
        }

        fn source_that_breaks_every_shared_rule() -> ExpandedSource {
            let blank_lines = "\n".repeat(Self::LINES_PAST_THE_LIMIT);
            ExpandedSource::expand(&format!(
                "(export wide)\n(defn wide (a b c unread) (let (unused 1)\n\
                 (if a 1 (if b 2 (if c 3 (if a 4 5)))){blank_lines}))"
            ))
        }

        fn wide_function_and_many_values() -> ExpandedSource {
            let values: String = (0..Self::VALUE_COUNT)
                .map(|index| format!("(export value{index})\n(def value{index} (if true (if true {index} 1) 2))\n"))
                .collect();
            ExpandedSource::expand(&format!(
                "(export wide)\n(defn wide (a b c d) (+ a b c d))\n{values}"
            ))
        }

        fn unread_parameter_and_many_unread_locals() -> ExpandedSource {
            let locals: String = (0..Self::VALUE_COUNT)
                .map(|index| format!(" (local value{index} 1)"))
                .collect();
            ExpandedSource::expand(&format!("(export area)\n(def area (fn (width){locals} 1))"))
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
    fn each_listed_rule_of_a_shared_walk_reports_in_the_walk_and_alone() {
        let source = LinterFixture::source_that_breaks_every_shared_rule();
        let warnings = SharedWarnings::of(&source);
        assert_eq!(warnings.silent_alone(), Vec::<&String>::new());
        assert_eq!(warnings.together, warnings.reported_alone());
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
    fn the_source_rules_past_their_budget_are_each_named() {
        let source = ExpandedSource::expand("(defn main ())");
        let titles = source.warning_titles_within(LinterFixture::TINY_STEP_LIMIT);
        assert!(
            titles[1].contains("`nesting-depth`, `function-arguments`, `function-lines`"),
            "{titles:?}"
        );
        assert!(!titles[0].contains("`nesting-depth`"), "{titles:?}");
    }

    #[test]
    fn a_shared_walk_past_the_limit_names_only_the_rules_that_pass_it_alone() {
        let source = LinterFixture::wide_function_and_many_values();
        assert_eq!(
            source.warning_titles_within(LinterFixture::VALUES_STEP_LIMIT),
            [
                "`nesting-depth` was not checked in `fixture`",
                "`wide` takes 4 parameters"
            ]
        );
    }

    #[test]
    fn a_definition_past_the_limit_keeps_the_warnings_of_the_rule_that_finishes_alone() {
        let source = LinterFixture::unread_parameter_and_many_unread_locals();
        let mut titles = source.warning_titles_within(LinterFixture::LOCALS_STEP_LIMIT);
        titles.retain(|title| !title.starts_with("`value"));
        assert_eq!(
            titles,
            [
                "`unused-binding` was not checked in `area`",
                "parameter `width` is never read"
            ]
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
            vec!["L0805", "L0801", "L0805"]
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
    fn no_rule_runs_on_a_generated_module() {
        let text = "(export area)\n(defn area (width) (let (unused 1) width))";
        let codes =
            |source: ExpandedSource| source.warning_codes_within(LinterFixture::TINY_STEP_LIMIT);
        assert_eq!(codes(ExpandedSource::expand(text)), vec!["L0805", "L0805"]);
        assert!(codes(ExpandedSource::expand_generated(text)).is_empty());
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
