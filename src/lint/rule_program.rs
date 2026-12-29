use std::cell::RefCell;
#[cfg(test)]
use std::path::PathBuf;

use rustc_hash::FxHashMap;

use super::binder_origins::BinderOrigins;
#[cfg(test)]
use super::built_prelude::BuiltPrelude;
use super::read_back::ReadBack;
use super::rule_failure::RuleFailure;
#[cfg(test)]
use crate::core::ModulePath;
use crate::core::{BindingArena, BindingId};
use crate::diagnostic::Diagnostic;
#[cfg(test)]
use crate::expand::SavedPrelude;
use crate::expand::{RuleEntries, RuleGlobal, SavedRules};
#[cfg(test)]
use crate::modules::ModuleSources;
#[cfg(test)]
use crate::run::MacroInterpreter;
use crate::source::SourceMap;

pub struct RuleProgram {
    saved: SavedRules,
    decoded: RefCell<FxHashMap<BindingId, RuleGlobal>>,
}

impl RuleProgram {
    pub fn new(saved: SavedRules) -> Self {
        Self {
            saved,
            decoded: RefCell::default(),
        }
    }

    pub fn entries(&self) -> RuleEntries {
        self.saved.entries()
    }

    pub fn read_back<'p>(
        &'p mut self,
        arena: &'p BindingArena,
        origins: BinderOrigins<'p>,
    ) -> ReadBack<'p> {
        ReadBack::new(arena, origins, self.saved.scopes_mut())
    }

    pub fn failure(&self, problem: Diagnostic, program: &SourceMap) -> RuleFailure {
        if problem.primary().span().source().is_set_apart() {
            RuleFailure::of(problem, &self.saved.sources())
        } else {
            RuleFailure::of(problem, program)
        }
    }

    pub fn global(&self, binding: BindingId) -> RuleGlobal {
        let mut decoded = self.decoded.borrow_mut();
        let global = decoded.entry(binding).or_insert_with(|| {
            self.saved
                .global(binding)
                .expect("the saved rules hold each global that a rule reads")
        });
        global.clone()
    }
}

#[cfg(test)]
impl RuleProgram {
    const SOURCE_RULES: &str = "tests/fixtures/lint/source_rules";

    pub fn of_built_prelude() -> Self {
        Self::new(BuiltPrelude::rules())
    }

    pub fn of_source_rules(name: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(Self::SOURCE_RULES);
        let module_sources = ModuleSources::new(root, PathBuf::new());
        let saved = SavedPrelude::build_with_rules(
            module_sources,
            &ModulePath::new(name),
            &MacroInterpreter,
        );
        Self::new(SavedPrelude::rules(saved.leak()).expect("the saved lint rules load"))
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use rustc_hash::FxHashMap;

    use super::RuleProgram;
    use crate::core::{BindingArena, BindingId, Builtin, Expr};
    use crate::expand::{RuleEntry, RuleGlobal};
    use crate::interpret::{GlobalValues, Interpreter, StepBudget, Value};
    use crate::lint::binder_origins::BinderOrigins;
    use crate::lint::bound_names::BoundNames;
    use crate::lint::expanded_source::ExpandedSource;
    use crate::lint::rule_host::{ProgramFacts, RuleHost};
    use crate::lint::spanned_forms::SpannedForms;
    use crate::reader::{Form, Symbol};
    use crate::source::Span;

    struct RuleProgramFixture;

    impl RuleProgramFixture {
        fn definition(rules: &RuleProgram, binding: BindingId) -> Rc<Expr> {
            match rules.global(binding) {
                RuleGlobal::Definition(definition) => definition,
                RuleGlobal::Builtin(_) => panic!("the binding is a definition of the lint rules"),
            }
        }
    }

    struct FailureFixture {
        rules: RuleProgram,
        source: ExpandedSource,
        names: BoundNames,
    }

    impl FailureFixture {
        fn new() -> Self {
            Self {
                rules: RuleProgram::of_built_prelude(),
                source: ExpandedSource::expand("(def width 2)\n(def area width)"),
                names: BoundNames::new(FxHashMap::default()),
            }
        }

        fn definition(&self) -> Span {
            self.source.span_of("(def area width)")
        }

        fn host(&self) -> RuleHost<'_> {
            let program = self.source.program();
            let facts = ProgramFacts {
                names: &self.names,
                bindings: &program.bindings,
                origins: program.macro_calls.origins.as_ref(),
                sources: self.source.sources(),
            };
            RuleHost::new(&self.rules, facts)
        }

        fn check(&self) -> Value {
            self.host()
                .global_value(
                    self.rules.entries().binding(RuleEntry::Check),
                    self.definition(),
                )
                .expect("the entry evaluates")
        }

        fn report_of(&self, function: &Value, arguments: [Form; 2]) -> String {
            let mut host = self.host();
            let span = self.definition();
            let arguments = arguments.map(Value::Form).into();
            let failed = Interpreter::new(&mut host, span, StepBudget::full())
                .call(function, arguments, span)
                .expect_err("the call fails");
            let failure = self.rules.failure(failed, self.source.sources());
            failure.report().to_string()
        }
    }

    struct ScopesFixture {
        rules: RuleProgram,
        source: ExpandedSource,
        arena: BindingArena,
    }

    impl ScopesFixture {
        fn new() -> Self {
            Self {
                rules: RuleProgram::of_built_prelude(),
                source: ExpandedSource::expand("(def one 1)"),
                arena: BindingArena::default(),
            }
        }

        fn read_back_symbol(&mut self) -> Symbol {
            let program = self.source.program();
            let definitions = self
                .rules
                .read_back(&program.bindings, BinderOrigins::of(program))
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
                origins: self.source.program().macro_calls.origins.as_ref(),
                sources: self.source.sources(),
            };
            RuleHost::new(&self.rules, facts)
                .listed_names(RuleEntry::Names, self.source.span_of("(def one 1)"))
                .expect("the rule names evaluate")
        }
    }

    #[test]
    fn a_rule_program_decodes_no_definition_until_a_rule_reads_one() {
        let rules = RuleProgram::of_built_prelude();
        assert!(rules.decoded.borrow().is_empty());
        RuleProgramFixture::definition(&rules, rules.entries().binding(RuleEntry::Check));
        assert_eq!(rules.decoded.borrow().len(), 1);
    }

    #[test]
    fn two_reads_of_a_rule_definition_share_one_decoded_value() {
        let rules = RuleProgram::of_built_prelude();
        let check = rules.entries().binding(RuleEntry::Check);
        let first = RuleProgramFixture::definition(&rules, check);
        let second = RuleProgramFixture::definition(&rules, check);
        assert!(Rc::ptr_eq(&first, &second));
    }

    #[test]
    fn a_rule_that_fails_on_a_form_inside_the_linted_definition_shows_the_program() {
        let fixture = FailureFixture::new();
        let message = SpannedForms::string(&"too narrow".into(), fixture.definition());
        let culprit = SpannedForms::symbol("width", fixture.source.span_of("width"));
        let fail = Value::Builtin(Builtin::Fail);
        let report = fixture.report_of(&fail, [message, culprit]);
        assert!(report.contains("too narrow"), "{report}");
        assert!(report.contains("--> fixture:2:11"), "{report}");
    }

    #[test]
    fn a_failure_inside_a_rule_shows_the_rule() {
        let fixture = FailureFixture::new();
        let rule = SpannedForms::symbol("unused-binding", fixture.definition());
        let no_table = SpannedForms::symbol("width", fixture.definition());
        let report = fixture.report_of(&fixture.check(), [rule, no_table]);
        assert!(report.contains("--> prelude/"), "{report}");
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
