use std::collections::BTreeSet;
use std::rc::Rc;

use super::Expander;
use super::expansion_limit::ExpansionLimit;
use super::failed_definition::DeclaredName;
use super::macro_call_lookup::MacroCallLookup;
use super::problems::ExpandProblems;
use crate::core::{BindingId, BindingKind, Declaration, ModuleDefinitions, ModulePath, Namespace};
use crate::diagnostic::Diagnostic;
use crate::interpret::{
    DefinitionQueries, ExpansionCallbacks, GlobalValues, Host, Lent, ModuleNotes, ModuleQueries,
    NameComparison, NotesTooLarge, SourceQueries, Value, Warnings,
};
use crate::modules::{
    ModuleOrigin, ModuleRecord, ModuleSources, ProjectFolder, ReservedModulePaths,
};
use crate::reader::{Form, LiteralForms, Symbol};
use crate::scope::{LargestCandidates, Phase, Resolution, ScopeSet, VisibleNames};
use crate::source::Span;

impl Host for Expander<'_> {}

impl<'s> Lent<Expander<'s>> for dyn GlobalValues {
    fn lend<T>(
        host: &mut Expander<'s>,
        use_group: impl for<'f> FnOnce(&'f mut Self::Facet<'f>) -> T,
    ) -> Option<T> {
        Some(use_group(host))
    }
}

impl<'s> Lent<Expander<'s>> for dyn ModuleQueries {
    fn lend<T>(
        host: &mut Expander<'s>,
        use_group: impl for<'f> FnOnce(&'f mut Self::Facet<'f>) -> T,
    ) -> Option<T> {
        Some(use_group(host))
    }
}

impl<'s> Lent<Expander<'s>> for dyn DefinitionQueries {
    fn lend<T>(
        host: &mut Expander<'s>,
        use_group: impl for<'f> FnOnce(&'f mut Self::Facet<'f>) -> T,
    ) -> Option<T> {
        Some(use_group(host))
    }
}

impl<'s> Lent<Expander<'s>> for dyn ModuleNotes {
    fn lend<T>(
        host: &mut Expander<'s>,
        use_group: impl for<'f> FnOnce(&'f mut Self::Facet<'f>) -> T,
    ) -> Option<T> {
        Some(use_group(host))
    }
}

impl<'s> Lent<Expander<'s>> for dyn NameComparison {
    fn lend<T>(
        host: &mut Expander<'s>,
        use_group: impl for<'f> FnOnce(&'f mut Self::Facet<'f>) -> T,
    ) -> Option<T> {
        Some(use_group(host))
    }
}

impl<'s> Lent<Expander<'s>> for dyn ExpansionCallbacks {
    fn lend<T>(
        host: &mut Expander<'s>,
        use_group: impl for<'f> FnOnce(&'f mut Self::Facet<'f>) -> T,
    ) -> Option<T> {
        Some(use_group(host))
    }
}

impl<'s> Lent<Expander<'s>> for dyn SourceQueries {
    fn lend<T>(
        host: &mut Expander<'s>,
        use_group: impl for<'f> FnOnce(&'f mut Self::Facet<'f>) -> T,
    ) -> Option<T> {
        Some(use_group(host))
    }
}

impl<'s> Lent<Expander<'s>> for dyn Warnings {
    fn lend<T>(
        host: &mut Expander<'s>,
        use_group: impl for<'f> FnOnce(&'f mut Self::Facet<'f>) -> T,
    ) -> Option<T> {
        Some(use_group(host))
    }
}

impl GlobalValues for Expander<'_> {
    fn global_value(&mut self, binding: BindingId, span: Span) -> Result<Value, Diagnostic> {
        match self.kind(binding) {
            BindingKind::CodeBuiltin(builtin) => Ok(Value::Builtin(builtin)),
            BindingKind::Global(_) => self.evaluate_global(binding, span),
            _ => Err(ExpandProblems::not_at_compile_time(
                self.tables.bindings.get(binding).name(),
                span,
            )),
        }
    }
}

impl Warnings for Expander<'_> {
    fn report_warning(&mut self, warning: Diagnostic) {
        self.problems.report_warning(warning);
    }
}

impl ModuleQueries for Expander<'_> {
    fn program_modules(&self) -> Vec<Symbol> {
        self.modules
            .records()
            .filter(|record| ModuleSources::is_written(record.path()))
            .map(ModuleRecord::symbol)
            .collect()
    }

    fn project_modules(&self) -> Vec<Symbol> {
        self.modules
            .records()
            .filter(|record| {
                let library = self.text_modules.owner_of(record.path());
                ModuleOrigin::new(record.path(), library.as_deref()).is_project()
            })
            .map(ModuleRecord::symbol)
            .collect()
    }

    fn module_exports(&self, path: &Symbol, span: Span) -> Result<Vec<Symbol>, Diagnostic> {
        let record = self.read_module_by_path(path, span)?;
        let names: BTreeSet<Rc<str>> = record
            .exports()
            .entries()
            .map(|(name, _, _)| name)
            .collect();
        Ok(names
            .into_iter()
            .map(|name| Symbol::with_scopes(name, record.scopes().set()))
            .collect())
    }

    fn module_definitions(&self, path: &Symbol, span: Span) -> Result<Vec<Symbol>, Diagnostic> {
        let record = self.read_module_by_path(path, span)?;
        let names = self
            .modules
            .find(record.path())
            .map_or_else(Rc::default, |module| {
                ModuleDefinitions::sorted_names(&self.tables.bindings, module)
            });
        let scopes = record.scopes().set();
        Ok(names
            .iter()
            .map(|name| Symbol::with_scopes(Rc::clone(name), scopes.clone()))
            .collect())
    }

    fn current_module(&self) -> Symbol {
        let module = self
            .current_module
            .expect("macro code runs while a module expands");
        self.modules.get(module).symbol()
    }

    fn module_symbol(&self, path: &Symbol, span: Span) -> Result<Symbol, Diagnostic> {
        let record = self.read_module_by_path(path, span)?;
        if ReservedModulePaths::is_compiler_provided(record.path()) {
            return Err(ExpandProblems::unknown_module(record.path(), span));
        }
        Ok(record.symbol())
    }
}

impl DefinitionQueries for Expander<'_> {
    fn definition_symbol(
        &self,
        term: &Symbol,
        name: String,
        span: Span,
    ) -> Result<Symbol, Diagnostic> {
        let binding = self.bound_term(term, span)?;
        Ok(Symbol::with_scopes(name, self.definition_scopes(binding)))
    }

    fn type_definition_symbol(&self, term: &Symbol, name: String) -> Symbol {
        let scopes = self
            .namespace_binding(term, Namespace::Type)
            .map_or_else(ScopeSet::default, |binding| self.definition_scopes(binding));
        Symbol::with_scopes(name, scopes)
    }

    fn definition_call(&self, term: &Symbol, span: Span) -> Result<Option<Form>, Diagnostic> {
        let binding = self.bound_term(term, span)?;
        Ok(self.defining_call(binding))
    }

    fn type_definition_call(&self, term: &Symbol) -> Option<Form> {
        let binding = self.namespace_binding(term, Namespace::Type)?;
        self.defining_call(binding)
    }
}

impl ModuleNotes for Expander<'_> {
    fn add_module_note(&mut self, key: &str, note: Form) -> Result<(), NotesTooLarge> {
        let module = self
            .current_module
            .expect("macro code runs while a module expands");
        self.tables.module_notes.add(module, key, note)
    }

    fn module_notes(&self, context: &Symbol, key: &str) -> Vec<Form> {
        self.modules
            .with_body_scopes(context.scopes())
            .map_or_else(Vec::new, |module| self.tables.module_notes.of(module, key))
    }
}

impl NameComparison for Expander<'_> {
    fn same_binding(&self, left: &Symbol, right: &Symbol) -> bool {
        let compared = ComparedNames::of(self.tables.table.visible_names(), left, right);
        if compared.mark_pair_bound_together() {
            return true;
        }
        left.name() == right.name() && compared.mark_bound_sides_of_equal_names()
    }

    fn is_pattern_head(&self, head: &Symbol) -> bool {
        self.resolve_pattern_head_use(head)
    }
}

impl ExpansionCallbacks for Expander<'_> {
    fn expand_call(&mut self, call: Form) -> Result<Option<Form>, Diagnostic> {
        let Some(binding) = self.macro_head(&call) else {
            let head = call
                .as_list()
                .and_then(|items| items.first())
                .and_then(Form::as_symbol);
            let is_macro = |binding| matches!(self.kind(binding), BindingKind::Macro(_));
            let names = self.tables.table.visible_names();
            if let Some(head) = head.filter(|head| names.hides_a_macro(head, self.phase, is_macro))
            {
                self.bindings()
                    .lookup(head, Namespace::Value)
                    .mark_bound_winner();
            }
            return Ok(None);
        };
        match self.discarded_expansion(binding, call) {
            Ok(expansion) => Ok(Some(expansion)),
            Err(failure) if ExpansionLimit::stopped(&failure) => {
                self.form_budgets.current().exhaust_if_passed(&failure);
                Err(failure)
            }
            Err(_) => Ok(None),
        }
    }

    fn set_macro_step_limit(&mut self, limit: u64) {
        self.form_budgets.current().steps().set_limit(limit);
    }

    fn declare_definition(&mut self, name: Form, declaration: Declaration) {
        let introduction = *self
            .introductions
            .last()
            .expect("macro code runs inside a macro call");
        self.declared_definitions
            .push(DeclaredName::new(name, declaration, introduction));
    }

    fn require_module(&mut self, path: &Symbol, span: Span) -> Result<Symbol, Diagnostic> {
        let path = ModulePath::new(path.name());
        if !ModuleSources::is_embedded_prelude(&path) || ModuleSources::is_internal(&path) {
            return Err(ExpandProblems::unknown_module(&path, span));
        }
        let module = self.load_module(&path, span)?;
        Ok(self.modules.get(module).symbol())
    }
}

impl SourceQueries for Expander<'_> {
    fn form_location(&self, form: &Form) -> String {
        let span = form.span();
        let file = self.sources.file(span.source());
        let position = self.sources.start_position(span);
        format!(
            "{}:{position}",
            self.module_sources.relative_name(file.name())
        )
    }

    fn project_folders(&self, form: &Form) -> Vec<ProjectFolder> {
        let file = self.sources.file(form.span().source());
        self.module_sources.project_folders(file.name())
    }

    fn introducing_macro(&self, form: &Form) -> Option<Rc<str>> {
        let origin = self
            .tables
            .macro_origins
            .calls
            .introducing_macro(form.span())?;
        Some(origin.name)
    }

    fn read_literal_form(
        &self,
        literal: Span,
        value: &str,
        character: usize,
    ) -> Option<(Form, usize)> {
        LiteralForms::new(self.sources.file(literal.source()), literal.range(), value)
            .read_at(character)
    }
}

impl Expander<'_> {
    fn read_module_by_path(
        &self,
        written: &Symbol,
        span: Span,
    ) -> Result<&ModuleRecord, Diagnostic> {
        let path = ModulePath::new(written.name());
        let module = self
            .text_modules
            .find_module(&self.modules, &path)
            .ok_or_else(|| ExpandProblems::unknown_module(&path, span))?;
        let record = self.modules.get(module);
        let introductions = self.tables.scopes.introductions();
        record
            .status()
            .note_path_read(written.scopes(), &introductions);
        Ok(record)
    }

    fn definition_scopes(&self, binding: BindingId) -> ScopeSet {
        if let Some(module) = self.definition_module(binding) {
            return self.modules.get(module).scopes().set();
        }
        match self.kind(binding) {
            BindingKind::KernelForm(_) | BindingKind::KernelType(_) | BindingKind::Boolean(_) => {
                self.prelude_scopes()
            }
            _ => ScopeSet::default(),
        }
    }

    fn prelude_scopes(&self) -> ScopeSet {
        let prelude = self
            .modules
            .find(&ModulePath::new(ReservedModulePaths::PRELUDE))
            .expect("macro code runs after the prelude module is registered");
        self.modules.get(prelude).scopes().set()
    }

    fn bound_term(&self, term: &Symbol, span: Span) -> Result<BindingId, Diagnostic> {
        self.term_binding(term)
            .ok_or_else(|| self.unbound(term, Namespace::Value, span))
    }

    pub(super) fn term_binding(&self, term: &Symbol) -> Option<BindingId> {
        [Namespace::Value, Namespace::Type]
            .into_iter()
            .find_map(|namespace| self.namespace_binding(term, namespace))
    }

    pub(super) fn namespace_binding(
        &self,
        term: &Symbol,
        namespace: Namespace,
    ) -> Option<BindingId> {
        match self
            .tables
            .table
            .resolve_use(term, namespace, Phase::Runtime)
        {
            Resolution::Bound(binding) => Some(binding),
            _ => None,
        }
    }
}

struct ComparedNames<'t> {
    lookups: [[LargestCandidates<'t>; 2]; 2],
}

impl<'t> ComparedNames<'t> {
    fn of(names: VisibleNames<'t>, left: &Symbol, right: &Symbol) -> Self {
        let lookups = [Namespace::Value, Namespace::Type].map(|namespace| {
            [left, right].map(|symbol| names.largest_candidates(symbol, namespace, Phase::Runtime))
        });
        Self { lookups }
    }

    fn mark_pair_bound_together(&self) -> bool {
        let Some(pair) = self.lookups.iter().find(|[left, right]| {
            let left_binding = left.bound();
            left_binding.is_some() && left_binding == right.bound()
        }) else {
            return false;
        };
        pair.iter().for_each(LargestCandidates::mark_bound_winner);
        true
    }

    fn mark_bound_sides_of_equal_names(&self) -> bool {
        let sides = self.lookups.iter().flatten();
        let unbound_everywhere = sides.clone().all(LargestCandidates::is_unbound);
        sides.for_each(LargestCandidates::mark_bound_winner);
        unbound_everywhere
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::rc::Rc;

    use super::Expander;
    use crate::core::{BindingInfo, BindingKind, Builtin};
    use crate::diagnostic::{Diagnostic, DiagnosticCode};
    use crate::expand::macro_origin::MacroOrigin;
    use crate::interpret::{
        DefinitionQueries, ExpansionCallbacks, GlobalValues, Host, Interpreter, ModuleNotes,
        ModuleQueries, NameComparison, SourceQueries, StepBudget, Value, Warnings,
    };
    use crate::modules::ModuleSources;
    use crate::reader::{Form, FormKind, Symbol};
    use crate::source::{SourceMap, Span};

    struct HostFixture {
        sources: SourceMap,
    }

    impl HostFixture {
        fn new() -> Self {
            Self {
                sources: SourceMap::default(),
            }
        }

        fn expander(&mut self) -> Expander<'_> {
            Expander::new(
                &mut self.sources,
                ModuleSources::new(PathBuf::new(), PathBuf::new()),
            )
        }

        fn global_value_of(&mut self, kind: BindingKind, span: Span) -> Result<(), Diagnostic> {
            let mut expander = self.expander();
            let binding =
                expander
                    .tables
                    .bindings
                    .add(BindingInfo::new("origin".into(), kind, None));
            expander.global_value(binding, span).map(drop)
        }

        fn span(&mut self) -> Span {
            let source = self.sources.add("sample.knv", "origin");
            Span::new(source, 0..6)
        }

        fn introducing_macro_at(&mut self, call_site: Span, binder: Span) -> Option<Rc<str>> {
            let hidden = self.hidden(binder);
            let expander = self.expander_with_origin_at(call_site);
            expander.introducing_macro(&hidden)
        }

        fn called_introducing_macro_at(&mut self, call_site: Span) -> Result<String, Diagnostic> {
            let builtin = Builtin::all()
                .find(|builtin| builtin.name() == "introducing-macro")
                .expect("the introducing-macro built-in exists");
            let hidden = Value::Form(self.hidden(call_site));
            let mut expander = self.expander_with_origin_at(call_site);
            let names = Interpreter::new(&mut expander, call_site, StepBudget::full()).call(
                &Value::Builtin(builtin),
                vec![hidden],
                call_site,
            )?;
            Ok(names
                .as_form()
                .map(Form::to_string)
                .expect("the built-in returns a form"))
        }

        fn expander_with_origin_at(&mut self, call_site: Span) -> Expander<'_> {
            let mut expander = self.expander();
            let origin = MacroOrigin {
                name: "hide-a-name".into(),
                defined: call_site,
                call_site,
                through_prelude: false,
                in_project: true,
            };
            expander
                .tables
                .macro_origins
                .calls
                .record(call_site, origin);
            expander
        }

        fn hidden(&self, binder: Span) -> Form {
            Form::new(FormKind::Symbol(Symbol::new("hidden")), binder)
        }
    }

    #[test]
    fn the_introducing_macro_built_in_names_the_macro_at_its_call() {
        let mut fixture = HostFixture::new();
        let call_site = fixture.span();
        let names = fixture.called_introducing_macro_at(call_site);
        assert!(matches!(names.as_deref(), Ok("(hide-a-name)")), "{names:?}");
    }

    #[test]
    fn a_form_at_a_macro_call_names_the_macro_that_introduced_it() {
        let mut fixture = HostFixture::new();
        let call_site = fixture.span();
        let name = fixture.introducing_macro_at(call_site, call_site);
        assert_eq!(name.as_deref(), Some("hide-a-name"));
    }

    #[test]
    fn a_form_written_inside_a_macro_call_names_no_macro() {
        let mut fixture = HostFixture::new();
        let call_site = fixture.span();
        let written = Span::new(call_site.source(), 1..4);
        assert_eq!(fixture.introducing_macro_at(call_site, written), None);
    }

    #[test]
    fn macro_code_cannot_read_a_binding_that_is_no_global() {
        let mut fixture = HostFixture::new();
        let span = fixture.span();
        let refusal = fixture
            .global_value_of(BindingKind::TypeVariable, span)
            .expect_err("a type variable has no value");
        assert_eq!(refusal.code(), Some(&DiagnosticCode::NOT_AT_COMPILE_TIME));
        let spans: Vec<Span> = refusal.labels().map(|label| label.span()).collect();
        assert_eq!(spans, vec![span]);
    }

    #[test]
    fn the_expander_offers_every_host_group() {
        let mut fixture = HostFixture::new();
        let mut expander = fixture.expander();
        assert!(
            expander.lend::<dyn GlobalValues, _>(|_| ()).is_some(),
            "global values"
        );
        assert!(
            expander.lend::<dyn ModuleQueries, _>(|_| ()).is_some(),
            "module queries"
        );
        assert!(
            expander.lend::<dyn DefinitionQueries, _>(|_| ()).is_some(),
            "definition queries"
        );
        assert!(
            expander.lend::<dyn ModuleNotes, _>(|_| ()).is_some(),
            "module notes"
        );
        assert!(
            expander.lend::<dyn NameComparison, _>(|_| ()).is_some(),
            "name comparison"
        );
        assert!(
            expander.lend::<dyn ExpansionCallbacks, _>(|_| ()).is_some(),
            "expansion callbacks"
        );
        assert!(
            expander.lend::<dyn SourceQueries, _>(|_| ()).is_some(),
            "source queries"
        );
        assert!(
            expander.lend::<dyn Warnings, _>(|_| ()).is_some(),
            "warnings"
        );
    }
}
