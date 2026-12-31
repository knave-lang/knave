use super::Expander;
use super::context::DefinitionContext;
use super::form_records::failed_form::FailedForm;
use super::form_records::reach_record::Defined;
use super::form_records::undefining_calls::UndefiningCall;
use super::rest_of_body::RestOfBody;
use super::spliced_forms::SplicedForm;
use crate::core::{
    Binder, BindingId, BindingKind, BodyItem, Declaration, DefinitionForm, Expr, ExprKind, Leaf,
    ModuleId, Namespace,
};
use crate::diagnostic::Diagnostic;
use crate::modules::ModuleSources;
use crate::reader::{Form, Symbol};
use crate::scope::Phase;

impl Expander<'_> {
    const DEFINERS_NOTE: &'static str = "definers";
    const FAILED_IMPORT_DECLARATIONS: [Declaration; 2] = [Declaration::Macro, Declaration::Type];

    pub(super) fn expand_top_level_head(
        &mut self,
        top_level: SplicedForm,
        context: &mut DefinitionContext,
    ) -> Result<SplicedForm, Diagnostic> {
        let mut failed_in_a_macro = false;
        let expanded = top_level.expanded_by(|form, macro_applied| {
            self.expand_head_with(form, |expander, binding, form| {
                macro_applied();
                let applied = expander.apply_definer(binding, form, context);
                failed_in_a_macro = applied.is_err();
                applied
            })
        });
        if expanded.is_err() && !failed_in_a_macro {
            self.records.reach.define(Defined::UnknownNames);
        }
        expanded
    }

    fn apply_definer(
        &mut self,
        definer: BindingId,
        call: Form,
        context: &mut DefinitionContext,
    ) -> Result<Form, Diagnostic> {
        self.declared_definitions.clear();
        let failing = self.records.failed.keep(&call);
        let expansion = self.apply_macro(definer, call, Some(context));
        if expansion.is_err() {
            self.bind_failed_names(context);
            if let Some(failed) = failing {
                self.record_failed_call(definer, &failed);
            }
        }
        expansion
    }

    fn record_failed_call(&mut self, called: BindingId, failed: &FailedForm) {
        let defined = if !self.is_prelude_macro(called) {
            Defined::UnknownNames
        } else if self.is_prelude_definer(called) {
            failed.defined_by_definer(&self.declared_definitions)
        } else {
            return;
        };
        self.records.reach.define(defined);
    }

    fn is_prelude_macro(&self, called: BindingId) -> bool {
        let module = self.kind(called).defining_module();
        module.is_some_and(|module| ModuleSources::is_prelude(self.modules.get(module).path()))
    }

    fn is_prelude_definer(&self, called: BindingId) -> bool {
        let called = self.tables.bindings.get(called);
        let Some(module) = called.kind().defining_module() else {
            return false;
        };
        let stated = self.tables.module_notes.of(module, Self::DEFINERS_NOTE);
        let mut definers = stated.iter().filter_map(Form::as_list).flatten();
        definers.any(|definer| {
            (definer.as_symbol()).is_some_and(|definer| definer.name() == called.name())
        })
    }

    pub(super) fn recording_failure<T>(
        &mut self,
        definition: DefinitionForm,
        form: Form,
        register: impl FnOnce(&mut Self, Form) -> Result<T, Diagnostic>,
    ) -> Result<T, Diagnostic> {
        let failing = self.records.failed.keep(&form);
        let registered = register(self, form);
        if registered.is_err()
            && let Some(failed) = failing
        {
            let defined = failed.defined_by_kernel(definition);
            self.records.reach.define(defined);
        }
        registered
    }

    pub(super) fn record_unknown_calls(&mut self) {
        for UndefiningCall { head, caller } in std::mem::take(&mut self.records.undefining) {
            self.spending(caller, |expander| {
                if !head.is_some_and(|head| expander.is_known_to_define_nothing(&head)) {
                    expander.records.reach.define(Defined::UnknownNames);
                }
            });
        }
    }

    fn is_known_to_define_nothing(&self, head: &Symbol) -> bool {
        let lookup = self.bindings().lookup(head, Namespace::Value);
        let is_a_macro = |called| matches!(self.kind(called), BindingKind::Macro(_));
        lookup.bound().is_some_and(|called| !is_a_macro(called))
            && self.tables.globals.failed_macro_use(&lookup).is_none()
    }

    pub(super) fn failed_macro_use(&self, form: &Form) -> Option<Expr> {
        let head = form.as_list()?.first()?.as_symbol()?;
        let lookup = self.bindings().lookup(head, Namespace::Value);
        let binding = self.tables.globals.failed_macro_use(&lookup)?;
        Some(Expr::new(ExprKind::Leaf(Leaf::Var(binding)), form.span()))
    }

    pub(super) fn bind_failed_call_names(&mut self, call: &Form, context: &DefinitionContext) {
        let module = self
            .current_module
            .expect("a top-level call expands inside a module");
        self.records.reach.define(Defined::UnknownNames);
        let arguments = call.as_list().into_iter().flatten().skip(1);
        for argument in arguments {
            if self.is_unbound_name(argument) {
                self.bind_failed_name(argument, Declaration::Value, module, context);
            }
        }
    }

    pub(super) fn bind_failed_imports(&mut self, names: &[Form], context: &DefinitionContext) {
        let module = self
            .current_module
            .expect("a `use` expands inside a module");
        for name in names {
            for declaration in Self::FAILED_IMPORT_DECLARATIONS {
                self.bind_failed_name(name, declaration, module, context);
            }
        }
    }

    fn is_unbound_name(&self, form: &Form) -> bool {
        form.as_symbol()
            .is_some_and(|symbol| self.bindings().resolve(symbol, Namespace::Value).is_none())
    }

    pub(super) fn bind_over_failed(
        &mut self,
        symbol: &Symbol,
        namespace: Namespace,
        binding: BindingId,
        phase: Phase,
    ) -> Result<(), BindingId> {
        match self.tables.table.bind(symbol, namespace, binding, phase) {
            Err(existing) if self.tables.globals.is_failed_definition(existing) => {
                self.forget_failed(existing);
                self.tables.table.bind(symbol, namespace, binding, phase)
            }
            bound => bound,
        }
    }

    fn forget_failed(&mut self, failed: BindingId) {
        self.tables.table.forget(|binding| binding == failed);
        self.tables.globals.forget_failed_definition(failed);
    }

    pub(super) fn bind_rejected_definitions(
        &mut self,
        rejected: Vec<Form>,
        rest_of_body: &mut RestOfBody,
        context: &DefinitionContext,
    ) -> Vec<BodyItem> {
        if rejected.is_empty() {
            return Vec::new();
        }
        let names = rejected
            .into_iter()
            .map(|name| (name, Declaration::Value))
            .collect();
        let binders = self.bind_failed_body_values(names, rest_of_body, context);
        binders
            .into_iter()
            .map(|binder| {
                let rejection = Self::placeholder(binder.span);
                BodyItem::Let(binder, rejection)
            })
            .collect()
    }

    pub(super) fn bind_failed_body_names(
        &mut self,
        failure: &Expr,
        rest_of_body: &mut RestOfBody,
        context: &DefinitionContext,
    ) -> Vec<BodyItem> {
        let names = self.declared_value_names();
        if names.is_empty() {
            return vec![BodyItem::Expr(failure.clone())];
        }
        let binders = self.bind_failed_body_values(names, rest_of_body, context);
        binders
            .into_iter()
            .map(|binder| BodyItem::Let(binder, failure.clone()))
            .collect()
    }

    fn bind_failed_body_values(
        &mut self,
        names: Vec<(Form, Declaration)>,
        rest_of_body: &mut RestOfBody,
        context: &DefinitionContext,
    ) -> Vec<Binder> {
        let scope = self.tables.scopes.fresh_local();
        rest_of_body.add_scope(scope);
        let binders: Vec<Binder> = names
            .into_iter()
            .filter_map(|(name, declaration)| {
                self.bind_failed_body_name(&rest_of_body.as_later_form(&name), declaration, context)
            })
            .collect();
        for binder in &binders {
            rest_of_body.record_failed_binding(binder.binding);
        }
        binders
    }

    fn bind_failed_body_name(
        &mut self,
        name: &Form,
        declaration: Declaration,
        context: &DefinitionContext,
    ) -> Option<Binder> {
        let binder = self.lower_binder(name, Some(context)).ok()?;
        self.tables
            .globals
            .record_failed_definition(binder.binding, declaration);
        Some(binder)
    }

    fn declared_value_names(&self) -> Vec<(Form, Declaration)> {
        self.declared_definitions
            .iter()
            .filter(|declared| declared.declaration().namespace() == Namespace::Value)
            .map(|declared| (declared.binder(), declared.declaration()))
            .collect()
    }

    fn bind_failed_names(&mut self, context: &DefinitionContext) {
        let module = self
            .current_module
            .expect("a top-level call expands inside a module");
        let declared = std::mem::take(&mut self.declared_definitions);
        for name in &declared {
            self.bind_failed_name(&name.binder(), name.declaration(), module, context);
        }
        self.declared_definitions = declared;
    }

    fn bind_failed_name(
        &mut self,
        name: &Form,
        declaration: Declaration,
        module: ModuleId,
        context: &DefinitionContext,
    ) {
        let namespace = declaration.namespace();
        let kind = Self::failed_kind(namespace, module);
        if let Ok(binding) = self.define_unrecorded_global(name, namespace, kind, context) {
            self.tables
                .globals
                .record_failed_definition(binding, declaration);
        }
    }

    fn failed_kind(namespace: Namespace, module: ModuleId) -> BindingKind {
        match namespace {
            Namespace::Value => BindingKind::Global(module),
            Namespace::Type => BindingKind::Struct(module),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::core::ModulePath;
    use crate::expand::FixtureRuntime;
    use crate::expand::form_records::declared_name::DeclaredName;
    use crate::modules::ModuleSources;
    use crate::source::SourceMap;

    struct ModulesFixture {
        sources: SourceMap,
    }

    impl ModulesFixture {
        fn new() -> Self {
            Self {
                sources: SourceMap::default(),
            }
        }

        fn expand(&mut self, modules: &[(&str, &str)]) -> FailureRecord {
            let ids: Vec<_> = modules
                .iter()
                .map(|(path, text)| (*path, self.sources.add(*path, *text)))
                .collect();
            let mut expander = Expander::new(
                &mut self.sources,
                ModuleSources::new(PathBuf::new(), PathBuf::new()),
                &FixtureRuntime,
            );
            for (path, id) in ids {
                expander.load_source_module(ModulePath::new(path), &[id]);
            }
            FailureRecord {
                declared: expander
                    .declared_definitions
                    .iter()
                    .filter_map(DeclaredName::name)
                    .map(str::to_owned)
                    .collect(),
                has_failed_definitions: expander.tables.globals.has_failed_definitions(),
            }
        }
    }

    struct FailureRecord {
        declared: Vec<String>,
        has_failed_definitions: bool,
    }

    #[test]
    fn a_failing_top_level_call_holds_only_its_own_declarations() {
        let record = ModulesFixture::new().expand(&[
            ("body", "(defn outer () 1 (defrule inner ((x) x)))"),
            ("top", "(defn area \"doc\" (w) w)"),
        ]);
        assert_eq!(record.declared, ["area"]);
    }

    #[test]
    fn a_failed_body_level_definer_is_forgotten_when_its_body_ends() {
        let record = ModulesFixture::new()
            .expand(&[("body", "(defn outer () (defmacro dsl \"doc\" (x) x) 1)")]);
        assert!(!record.has_failed_definitions);
    }
}
