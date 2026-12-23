use std::path::PathBuf;
use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::problems::LintProblems;
use super::read_back::ReadBack;
use super::rule_entries::RuleEntries;
use super::rule_failure::RuleFailure;
use super::rule_global::RuleGlobal;
use crate::core::{BindingArena, BindingId, BindingKind, Expr, ModulePath};
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::expand::{Expander, PreludeState, Program};
use crate::modules::{EmbeddedModules, ModuleSources};
use crate::source::{SourceId, SourceMap, Span};

pub struct RuleProgram {
    sources: SourceMap,
    program: Program,
    definitions: FxHashMap<BindingId, Rc<Expr>>,
    entries: RuleEntries,
}

impl RuleProgram {
    const CHECK: &str = "check-rule";
    const CHECK_MODULE: &str = "check-module";
    const KEPT: &str = "kept-definition?";
    pub(super) const RULES: &str = "rule-names";
    pub(super) const TESTS: &str = "test-functions";
    const LOADER: &str = "lint-rules";

    pub fn expand_on(prelude: PreludeState) -> Result<Self, RuleFailure> {
        let (mut sources, loader) = Self::loader_sources();
        let expander = Expander::with_prelude(&mut sources, Self::module_sources(), prelude);
        Self::finish(
            expander.expand(ModulePath::new(Self::LOADER), loader),
            sources,
        )
    }

    pub fn expand_from_sources() -> Result<Self, RuleFailure> {
        let (mut sources, loader) = Self::loader_sources();
        let expander = Expander::new(&mut sources, Self::module_sources());
        Self::finish(
            expander.expand(ModulePath::new(Self::LOADER), loader),
            sources,
        )
    }

    fn loader_sources() -> (SourceMap, SourceId) {
        let mut sources = SourceMap::default();
        let uses = format!(
            "(use {} {} {} {} {} {})",
            EmbeddedModules::LINT,
            Self::CHECK,
            Self::CHECK_MODULE,
            Self::KEPT,
            Self::RULES,
            Self::TESTS
        );
        let loader = sources.add(Self::LOADER, uses);
        (sources, loader)
    }

    fn module_sources() -> ModuleSources {
        ModuleSources::new(PathBuf::new(), PathBuf::new())
    }

    fn finish(
        expanded: Result<Program, Diagnostics>,
        sources: SourceMap,
    ) -> Result<Self, RuleFailure> {
        match expanded {
            Ok(program) => Ok(Self::of(sources, program)),
            Err(diagnostics) => Err(RuleFailure::of_all(&diagnostics, &sources)),
        }
    }

    fn of(sources: SourceMap, program: Program) -> Self {
        let definitions = program
            .modules
            .iter()
            .flat_map(|module| module.definitions())
            .map(|(binding, value)| (binding, Rc::clone(value)))
            .collect();
        let entries = RuleEntries {
            check: Self::export_named(&program, Self::CHECK),
            check_module: Self::export_named(&program, Self::CHECK_MODULE),
            kept: Self::export_named(&program, Self::KEPT),
            names: Self::export_named(&program, Self::RULES),
            tests: Self::export_named(&program, Self::TESTS),
        };
        Self {
            sources,
            program,
            definitions,
            entries,
        }
    }

    fn export_named(program: &Program, name: &str) -> BindingId {
        program
            .export_named(EmbeddedModules::LINT, name)
            .expect("the lint module exports its entries")
    }

    pub fn entries(&self) -> RuleEntries {
        self.entries
    }

    pub fn read_back<'p>(&'p mut self, bindings: &'p BindingArena) -> ReadBack<'p> {
        ReadBack::new(bindings, &mut self.program.scopes)
    }

    pub fn failure(&self, problem: Diagnostic) -> RuleFailure {
        RuleFailure::of(problem, &self.sources)
    }

    pub fn global(&self, binding: BindingId, span: Span) -> Result<RuleGlobal<'_>, Diagnostic> {
        if let BindingKind::CodeBuiltin(builtin) = self.program.bindings.get(binding).kind() {
            return Ok(RuleGlobal::Builtin(builtin));
        }
        self.definitions
            .get(&binding)
            .map(RuleGlobal::Definition)
            .ok_or_else(|| {
                LintProblems::outside_rules(self.program.bindings.get(binding).name(), span)
            })
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::{FxHashMap, FxHashSet};

    use super::RuleProgram;
    use crate::core::BindingArena;
    use crate::expand::PreludeState;
    use crate::lint::bound_names::BoundNames;
    use crate::lint::expanded_source::ExpandedSource;
    use crate::lint::rule_entries::RuleEntries;
    use crate::lint::rule_host::{ProgramFacts, RuleHost};
    use crate::reader::{Form, Symbol};

    struct ScopesFixture {
        rules: RuleProgram,
        source: ExpandedSource,
        arena: BindingArena,
    }

    impl ScopesFixture {
        fn new() -> Self {
            Self {
                rules: RuleProgram::expand_from_sources().expect("the lint rules expand"),
                source: ExpandedSource::expand("(def one 1)"),
                arena: BindingArena::default(),
            }
        }

        fn read_back_symbol(&mut self) -> Symbol {
            let program = self.source.program();
            let definitions = self
                .rules
                .read_back(&program.bindings)
                .definitions(program.modules.iter());
            let one = definitions
                .iter()
                .find(|definition| definition.name.as_ref() == "one")
                .expect("the source defines one");
            let parts = one.form.as_list().expect("a definition is a list");
            parts[1]
                .as_symbol()
                .expect("a definition names its binding")
                .clone()
        }

        fn rule_name_symbols(&self) -> Vec<Form> {
            let names = BoundNames::new(FxHashMap::default());
            let facts = ProgramFacts {
                names: &names,
                bindings: &self.arena,
                origins: self.source.program().call_origins.as_ref(),
                sources: self.source.sources(),
            };
            RuleHost::new(&self.rules, facts)
                .rule_names(self.source.span_of("(def one 1)"))
                .expect("the rule names evaluate")
        }
    }

    struct SavedPreludeRules;

    impl SavedPreludeRules {
        fn expand() -> RuleProgram {
            let state = PreludeState::load(PreludeState::build().save().leak())
                .expect("the saved prelude loads");
            RuleProgram::expand_on(state)
                .unwrap_or_else(|_| panic!("the lint rules expand on the saved prelude"))
        }
    }

    #[test]
    fn the_lint_module_expands_fresh_on_the_saved_prelude_with_its_five_entries() {
        let rules = SavedPreludeRules::expand();
        let RuleEntries {
            check,
            check_module,
            kept,
            names,
            tests,
        } = rules.entries();
        let entries = [check, check_module, kept, names, tests];
        let distinct: FxHashSet<_> = entries.into_iter().collect();
        assert_eq!(distinct.len(), entries.len());
        let bindings = &rules.program.bindings;
        assert!(entries.iter().all(|entry| !bindings.is_saved(*entry)));
    }

    #[test]
    fn a_read_back_scope_follows_every_scope_of_the_rule_program() {
        let mut fixture = ScopesFixture::new();
        let read_back = fixture.read_back_symbol();
        let rule_names = fixture.rule_name_symbols();
        let rule_scopes_reach_it = rule_names.iter().filter_map(Form::as_symbol).any(|name| {
            name.scopes()
                .any(|scope| read_back.scopes().any(|fresh| scope >= fresh))
        });
        let rule_names_carry_scopes = rule_names
            .iter()
            .filter_map(Form::as_symbol)
            .all(|name| name.scopes().any(|_| true));
        assert!(!rule_names.is_empty() && rule_names_carry_scopes);
        assert!(!rule_scopes_reach_it);
    }
}
