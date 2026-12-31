use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::bound_names::BoundNames;
use super::listed_names::ListedNames;
use super::rule_budget::RuleBudget;
use super::rule_call::RuleCall;
use super::rule_program::RuleProgram;
use super::spanned_forms::SpannedForms;
use crate::core::{BindingArena, BindingId, BindingKind};
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::expand::{MacroCallLookup, RuleEntry, RuleGlobal};
use crate::interpret::{
    BooleanSymbols, DefinitionQueries, ExpansionCallbacks, GlobalValues, Host, Interpreter,
    ModuleNotes, ModuleQueries, NameComparison, SourceQueries, StepBudget, Value, Warnings,
};
use crate::modules::ProjectFolder;
use crate::reader::{Form, LiteralForms, Symbol};
use crate::scope::ScopeSet;
use crate::source::{SourceKind, SourceMap, Span};

pub struct RuleHost<'h> {
    rules: &'h RuleProgram,
    program: ProgramFacts<'h>,
    values: FxHashMap<BindingId, Value>,
    warnings: Diagnostics,
    boolean_symbols: BooleanSymbols,
}

pub struct ProgramFacts<'h> {
    pub names: &'h BoundNames,
    pub bindings: &'h BindingArena,
    pub origins: &'h dyn MacroCallLookup,
    pub sources: &'h SourceMap,
}

impl<'h> RuleHost<'h> {
    pub fn new(rules: &'h RuleProgram, program: ProgramFacts<'h>) -> Self {
        Self {
            rules,
            program,
            values: FxHashMap::default(),
            warnings: Diagnostics::default(),
            boolean_symbols: BooleanSymbols::new(&ScopeSet::default()),
        }
    }

    pub fn into_warnings(self) -> Diagnostics {
        self.warnings
    }

    pub fn listed_names(&mut self, entry: RuleEntry, span: Span) -> Result<Vec<Form>, Diagnostic> {
        let names = self.entry_value(entry, span)?;
        ListedNames::of_entry(entry.name(), &names, span)
    }

    pub fn test_functions(&mut self, notes: Value, span: Span) -> Result<Vec<Form>, Diagnostic> {
        let tests = self.entry_value(RuleEntry::Tests, span)?;
        let functions =
            Interpreter::new(self, span, StepBudget::full()).call(&tests, vec![notes], span)?;
        ListedNames::of_entry(RuleEntry::Tests.name(), &functions, span)
    }

    pub fn check_or_report_nothing(
        &mut self,
        call: RuleCall,
        step_limit: u64,
    ) -> Result<(), Diagnostic> {
        let reported_before = self.warnings.len();
        self.check(call, step_limit).inspect_err(|_| {
            self.warnings.split_off(reported_before);
        })
    }

    pub fn check(&mut self, call: RuleCall, step_limit: u64) -> Result<(), Diagnostic> {
        let span = call.span;
        let check = self.entry_value(call.entry, span)?;
        Interpreter::new(self, span, RuleBudget::of(step_limit))
            .call(&check, call.arguments, span)
            .map(|_| ())
    }

    pub fn is_kept(&mut self, name: &str, span: Span, step_limit: u64) -> Result<bool, Diagnostic> {
        let binder = SpannedForms::symbol(name, span);
        match self.answers_kept(binder, step_limit) {
            Err(failure) if RuleBudget::is_passed_by(&failure) => Ok(true),
            answer => answer,
        }
    }

    fn answers_kept(&mut self, binder: Form, step_limit: u64) -> Result<bool, Diagnostic> {
        let span = binder.span();
        let budget = RuleBudget::of(step_limit);
        let kept = self.entry_value(RuleEntry::Kept, span)?;
        let answer =
            Interpreter::new(self, span, budget).call(&kept, vec![Value::Form(binder)], span)?;
        Ok(answer.as_boolean() == Some(true))
    }

    fn entry_value(&mut self, entry: RuleEntry, span: Span) -> Result<Value, Diagnostic> {
        self.global_value(self.rules.entries().binding(entry), span)
    }

    fn evaluate(&mut self, binding: BindingId, span: Span) -> Result<Value, Diagnostic> {
        let rules = self.rules;
        let value = match rules.global(binding) {
            RuleGlobal::Builtin(builtin) => Value::Builtin(builtin),
            RuleGlobal::Definition(definition) => {
                Interpreter::new(self, span, StepBudget::full()).evaluate(&definition)?
            }
        };
        self.values.insert(binding, value.clone());
        Ok(value)
    }

    fn binding_kind(&self, symbol: &Symbol) -> Option<BindingKind> {
        let binding = self.program.names.binding_of(symbol)?;
        Some(self.program.bindings.get(binding).kind())
    }
}

impl Host for RuleHost<'_> {
    fn global_values(&mut self) -> Option<&mut dyn GlobalValues> {
        Some(self)
    }

    fn module_queries(&mut self) -> Option<&mut dyn ModuleQueries> {
        None
    }

    fn definition_queries(&mut self) -> Option<&mut dyn DefinitionQueries> {
        None
    }

    fn module_notes(&mut self) -> Option<&mut dyn ModuleNotes> {
        None
    }

    fn name_comparison(&mut self) -> Option<&mut dyn NameComparison> {
        Some(self)
    }

    fn expansion_callbacks(&mut self) -> Option<&mut dyn ExpansionCallbacks> {
        None
    }

    fn source_queries(&mut self) -> Option<&mut dyn SourceQueries> {
        Some(self)
    }

    fn warnings(&mut self) -> Option<&mut dyn Warnings> {
        Some(self)
    }
}

impl GlobalValues for RuleHost<'_> {
    fn global_value(&mut self, binding: BindingId, span: Span) -> Result<Value, Diagnostic> {
        match self.values.get(&binding) {
            Some(value) => Ok(value.clone()),
            None => self.evaluate(binding, span),
        }
    }

    fn boolean_symbols(&self) -> &BooleanSymbols {
        &self.boolean_symbols
    }
}

impl NameComparison for RuleHost<'_> {
    fn same_binding(&self, left: &Symbol, right: &Symbol) -> bool {
        self.program
            .names
            .binding_of(left)
            .is_some_and(|binding| self.program.names.binding_of(right) == Some(binding))
    }

    fn is_pattern_head(&self, head: &Symbol) -> bool {
        matches!(
            self.binding_kind(head),
            Some(BindingKind::Struct(_) | BindingKind::Variant(..))
        )
    }
}

impl SourceQueries for RuleHost<'_> {
    fn form_location(&self, form: &Form) -> String {
        self.program.sources.locations().named(form.span())
    }

    fn is_folder(&self, form: &Form) -> bool {
        let source = form.span().source();
        !source.is_set_apart() && self.program.sources.file(source).kind() == SourceKind::Folder
    }

    fn project_folders(&self, _form: &Form) -> Vec<ProjectFolder> {
        Vec::new()
    }

    fn introducing_macro(&self, form: &Form) -> Option<Rc<str>> {
        let origin = self.program.origins.introducing_macro(form.span())?;
        Some(origin.name)
    }

    fn read_literal_form(
        &self,
        literal: Span,
        value: &str,
        character: usize,
    ) -> Option<(Form, usize)> {
        let file = self.program.sources.file(literal.source());
        LiteralForms::new(file, literal.range(), value).read_at(character)
    }
}

impl Warnings for RuleHost<'_> {
    fn report_warning(&mut self, warning: Diagnostic) {
        self.warnings.push(warning);
    }
}

#[cfg(test)]
mod tests {
    use super::{ProgramFacts, RuleHost};
    use crate::core::{BindingArena, BindingId, BindingInfo, BindingKind, ModuleId};
    use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
    use crate::expand::RuleEntry;
    use crate::interpret::{Host, NameComparison, SourceQueries, StepBudget, Warnings};
    use crate::lint::binding_symbols::BindingSymbols;
    use crate::lint::bound_names::BoundNames;
    use crate::lint::expanded_source::ExpandedSource;
    use crate::lint::rule_program::RuleProgram;
    use crate::reader::{Form, FormKind, Symbol};
    use crate::source::{SourceId, SourceMap, Span};

    struct HostFixture {
        rules: RuleProgram,
        source: ExpandedSource,
        arena: BindingArena,
        names: BoundNames,
        made: Vec<Symbol>,
    }

    impl HostFixture {
        const TEXT: &str = "(defrule with-scratch ((body) (let (scratch 0) body)))\n(defn area (width) (with-scratch width))\n(def phrase \"(a b)\")\n";
        const CALL: &str = "(with-scratch width)";
        const ONE_STEP: u64 = 1;
        const LITERAL: &str = "\"(a b)\"";

        fn new() -> Self {
            let mut source = ExpandedSource::expand(Self::TEXT);
            let mut arena = BindingArena::default();
            let total = Self::add(&mut arena, BindingKind::Local);
            let other_total = Self::add(&mut arena, BindingKind::Local);
            let point = Self::add(&mut arena, BindingKind::Struct(ModuleId::new(0)));
            let mut symbols = BindingSymbols::new(&arena, source.supply());
            let made = [total, total, other_total, point]
                .iter()
                .map(|binding| symbols.symbol(*binding))
                .collect();
            let names = symbols.into_names();
            Self {
                rules: RuleProgram::of_built_prelude(),
                source,
                arena,
                names,
                made,
            }
        }

        fn add(arena: &mut BindingArena, kind: BindingKind) -> BindingId {
            arena.add(BindingInfo::new("total".into(), kind, None))
        }

        fn host(&self) -> RuleHost<'_> {
            self.host_over(self.source.sources())
        }

        fn host_over<'h>(&'h self, sources: &'h SourceMap) -> RuleHost<'h> {
            let facts = ProgramFacts {
                names: &self.names,
                bindings: &self.arena,
                origins: self.source.program().macro_calls.origins.as_ref(),
                sources,
            };
            RuleHost::new(&self.rules, facts)
        }

        fn form_at(&self, text: &str) -> Form {
            Form::new(
                FormKind::Symbol(Symbol::new("form")),
                self.source.span_of(text),
            )
        }

        fn form_in(source: SourceId) -> Form {
            Form::new(
                FormKind::Symbol(Symbol::new("form")),
                Span::new(source, 0..0),
            )
        }

        fn warning(&self) -> Diagnostic {
            let span = self.source.span_of(Self::CALL);
            Diagnostic::warning(
                DiagnosticCode::UNUSED_BINDING,
                "unread",
                Label::new(span, "here"),
            )
        }
    }

    #[test]
    fn offers_only_the_groups_a_rule_needs() {
        let fixture = HostFixture::new();
        let mut host = fixture.host();
        assert!(host.global_values().is_some());
        assert!(host.name_comparison().is_some());
        assert!(host.source_queries().is_some());
        assert!(host.warnings().is_some());
        assert!(host.module_queries().is_none());
        assert!(host.definition_queries().is_none());
        assert!(host.module_notes().is_none());
        assert!(host.expansion_callbacks().is_none());
    }

    #[test]
    fn two_symbols_of_one_binding_are_the_same_binding() {
        let fixture = HostFixture::new();
        assert!(
            fixture
                .host()
                .same_binding(&fixture.made[0], &fixture.made[1])
        );
    }

    #[test]
    fn symbols_of_two_bindings_of_one_name_differ() {
        let fixture = HostFixture::new();
        assert!(
            !fixture
                .host()
                .same_binding(&fixture.made[0], &fixture.made[2])
        );
    }

    #[test]
    fn a_kernel_head_is_no_binding() {
        let fixture = HostFixture::new();
        let head = Symbol::new("local");
        assert!(!fixture.host().same_binding(&head, &head));
    }

    #[test]
    fn a_struct_heads_a_pattern_and_a_local_does_not() {
        let fixture = HostFixture::new();
        assert!(fixture.host().is_pattern_head(&fixture.made[3]));
        assert!(!fixture.host().is_pattern_head(&fixture.made[0]));
    }

    #[test]
    fn locates_a_form_by_its_file_line_and_column() {
        let fixture = HostFixture::new();
        let location = fixture
            .host()
            .form_location(&fixture.form_at(HostFixture::CALL));
        assert_eq!(location, "fixture:2:20");
    }

    #[test]
    fn places_no_form_in_a_project_folder() {
        let fixture = HostFixture::new();
        let folders = fixture
            .host()
            .project_folders(&fixture.form_at(HostFixture::CALL));
        assert!(folders.is_empty());
    }

    #[test]
    fn names_the_macro_whose_call_introduced_a_form() {
        let fixture = HostFixture::new();
        let introducing = fixture
            .host()
            .introducing_macro(&fixture.form_at(HostFixture::CALL));
        assert_eq!(introducing.as_deref(), Some("with-scratch"));
    }

    #[test]
    fn names_no_macro_for_a_written_form() {
        let fixture = HostFixture::new();
        let written = fixture.form_at("(width)");
        assert_eq!(fixture.host().introducing_macro(&written), None);
    }

    #[test]
    fn reads_a_form_inside_a_string_literal() {
        let fixture = HostFixture::new();
        let literal = fixture.source.span_of(HostFixture::LITERAL);
        let read = fixture.host().read_literal_form(literal, "(a b)", 0);
        assert_eq!(
            read.map(|(form, _)| form.to_string()).as_deref(),
            Some("(a b)")
        );
    }

    #[test]
    fn keeps_each_warning_a_rule_reports() {
        let fixture = HostFixture::new();
        let mut host = fixture.host();
        host.report_warning(fixture.warning());
        assert_eq!(host.into_warnings().len(), 1);
    }

    #[test]
    fn only_a_folder_of_the_program_is_a_folder() {
        let fixture = HostFixture::new();
        let mut sources = SourceMap::default();
        let folder = sources.add_folder("src/");
        let file = sources.add("src/main.knv", "");
        let host = fixture.host_over(&sources);
        assert!(host.is_folder(&HostFixture::form_in(folder)));
        assert!(!host.is_folder(&HostFixture::form_in(file)));
        assert!(!host.is_folder(&HostFixture::form_in(folder.set_apart())));
    }

    #[test]
    fn evaluates_the_rule_names_of_the_lint_module() {
        let fixture = HostFixture::new();
        let names = fixture
            .host()
            .listed_names(RuleEntry::Names, fixture.source.span_of(HostFixture::CALL))
            .expect("the rule names evaluate");
        let written: Vec<String> = names.iter().map(Form::to_string).collect();
        assert_eq!(
            written,
            [
                "unused-binding",
                "unused-parameter",
                "unreachable-definition",
                "unused-import",
                "exported-for-tests",
                "nesting-depth",
                "function-arguments",
                "module-lines",
                "function-lines",
                "unused-value",
                "loop-without-recur"
            ]
        );
    }

    #[test]
    fn a_kept_test_within_its_step_limit_gives_its_own_answer() {
        let fixture = HostFixture::new();
        let mut host = fixture.host();
        let span = Span::new(SourceId::new(0), 0..0);
        let limit = StepBudget::DEFAULT_LIMIT;
        assert!(matches!(host.is_kept("_kept", span, limit), Ok(true)));
        assert!(matches!(host.is_kept("helper", span, limit), Ok(false)));
    }

    #[test]
    fn a_kept_test_past_its_step_limit_keeps_the_name() {
        let fixture = HostFixture::new();
        let mut host = fixture.host();
        let span = Span::new(SourceId::new(0), 0..0);
        assert!(matches!(
            host.is_kept("helper", span, HostFixture::ONE_STEP),
            Ok(true)
        ));
    }
}
