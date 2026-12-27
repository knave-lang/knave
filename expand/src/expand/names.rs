mod foreign_names;
mod name_context;
mod similar_names;
mod written_use;

use super::Expander;
use super::binder_site::BinderSite;
use super::compile_time_check::MacroCodeTrial;
use super::context::DefinitionContext;
use super::hidden_kernel_type::HiddenKernelType;
use super::macro_call_lookup::MacroCallLookup;
use super::namespace_problems::NamespaceProblems;
use super::problems::ExpandProblems;
use super::recorded_inputs::BoundName;
use crate::core::{BindingId, BindingInfo, BindingKind, ModuleId, Namespace};
use crate::diagnostic::Diagnostic;
use crate::interpret::Warnings;
use crate::reader::{Form, Symbol};
use crate::scope::{Phase, Resolution};
use crate::source::Span;
use foreign_names::{ForeignNameHint, ForeignNames};
pub(super) use name_context::NameContext;
use similar_names::SimilarNames;
pub(super) use written_use::WrittenUse;

impl Expander<'_> {
    pub(super) fn resolve_use(
        &mut self,
        symbol: &Symbol,
        namespace: Namespace,
        span: Span,
    ) -> Result<BindingId, Diagnostic> {
        match self.tables.table.resolve_use(symbol, namespace, self.phase) {
            Resolution::Bound(binding) => Ok(binding),
            Resolution::Unbound => Err(self.unbound(symbol, namespace, span)),
            Resolution::Ambiguous(bindings) => {
                let definitions = bindings
                    .iter()
                    .filter_map(|binding| self.tables.bindings.get(*binding).span())
                    .collect();
                Err(ExpandProblems::ambiguous(symbol.name(), span, definitions))
            }
        }
    }

    pub(super) fn try_resolve_use(
        &self,
        symbol: &Symbol,
        namespace: Namespace,
    ) -> Option<BindingId> {
        self.bindings().resolve_use(symbol, namespace)
    }

    pub(super) fn kind(&self, binding: BindingId) -> BindingKind {
        self.tables.bindings.get(binding).kind()
    }

    pub(super) fn define_local(
        &mut self,
        binder: &Form,
        namespace: Namespace,
        kind: BindingKind,
        context: Option<&DefinitionContext>,
    ) -> Result<BindingId, Diagnostic> {
        let binding = self.define(binder, namespace, kind, self.phase, context)?;
        if kind == BindingKind::Local {
            self.note_origin(binding, binder);
        }
        Ok(binding)
    }

    pub(super) fn define_global(
        &mut self,
        binder: &Form,
        namespace: Namespace,
        kind: BindingKind,
        context: &DefinitionContext,
    ) -> Result<BindingId, Diagnostic> {
        self.note_bound(binder, namespace);
        let binding = self.define(binder, namespace, kind, Phase::Runtime, Some(context))?;
        self.note_origin(binding, binder);
        if matches!(kind, BindingKind::Macro(_)) {
            self.tables.global_macros.push((binding, binder.clone()));
        }
        Ok(binding)
    }

    pub(super) fn define_unrecorded_global(
        &mut self,
        binder: &Form,
        namespace: Namespace,
        kind: BindingKind,
        context: &DefinitionContext,
    ) -> Result<BindingId, Diagnostic> {
        self.define(binder, namespace, kind, Phase::Runtime, Some(context))
    }

    pub(super) fn bind_import(
        &mut self,
        symbol: &Symbol,
        namespace: Namespace,
        binding: BindingId,
        span: Span,
    ) -> Result<(), Diagnostic> {
        self.recorded_inputs.note_bound(span, || {
            Some(BoundName {
                name: symbol.shared_name(),
                namespace,
                span,
            })
        });
        self.bind_over_failed(symbol, namespace, binding, Phase::Runtime)
            .map_err(|existing| {
                ExpandProblems::duplicate(
                    symbol.name(),
                    span,
                    self.tables.bindings.get(existing).span(),
                )
            })?;
        let hidden = HiddenKernelType::of(symbol.name(), namespace, self.kind(binding))
            .filter(|_| !self.expands_library_module());
        if let Some(hidden) = hidden
            && let Some(reach) = self.tables.macro_origins.reach(
                &self.tables.scopes,
                self.sources,
                &BinderSite::new(symbol, span),
            )
        {
            self.problems.report_warning(hidden.at_import(&reach));
        }
        Ok(())
    }

    fn note_bound(&mut self, binder: &Form, namespace: Namespace) {
        let tables = &self.tables;
        self.recorded_inputs.note_bound(binder.span(), || {
            let symbol = binder
                .as_symbol()
                .filter(|_| !tables.scopes.introductions().carried_by_binder(binder))?;
            Some(BoundName {
                name: symbol.shared_name(),
                namespace,
                span: binder.span(),
            })
        });
    }

    fn define(
        &mut self,
        binder: &Form,
        namespace: Namespace,
        kind: BindingKind,
        phase: Phase,
        context: Option<&DefinitionContext>,
    ) -> Result<BindingId, Diagnostic> {
        let mut binder = binder.clone();
        if let Some(context) = context {
            context.strip_use_sites(&mut binder);
        }
        let span = binder.span();
        let symbol = binder.as_symbol().ok_or_else(|| {
            NamespaceProblems::wrong_namespace(&binder.to_string(), "a name", span)
        })?;
        Self::reject_keyword_binder(symbol.name(), span)?;
        let info = BindingInfo::new(symbol.shared_name(), kind, Some(span));
        let binding = self.tables.bindings.add(info);
        self.bind_over_failed(symbol, namespace, binding, phase)
            .inspect_err(|_| self.remember_duplicate_definition(symbol, binding))
            .map_err(|existing| {
                ExpandProblems::duplicate(
                    symbol.name(),
                    span,
                    self.tables.bindings.get(existing).span(),
                )
            })?;
        let hidden = HiddenKernelType::of(symbol.name(), namespace, kind)
            .filter(|_| !self.expands_library_module());
        if let Some(hidden) = hidden
            && let Some(reach) = self.tables.macro_origins.reach(
                &self.tables.scopes,
                self.sources,
                &BinderSite::new(symbol, span),
            )
        {
            self.problems.report_warning(hidden.at_definition(&reach));
        }
        Ok(binding)
    }

    fn remember_duplicate_definition(&mut self, symbol: &Symbol, binding: BindingId) {
        if let Some(module) = self.definition_module(binding) {
            self.duplicate_definitions.remember(module, symbol);
        }
    }

    pub(super) fn unbound(
        &mut self,
        symbol: &Symbol,
        namespace: Namespace,
        span: Span,
    ) -> Diagnostic {
        let definition = self.introduced_name(span, symbol.name());
        let primary = definition.unwrap_or(span);
        let diagnostic = self.unbound_with_suggestion(symbol, namespace, primary);
        match (
            definition,
            self.tables.macro_origins.calls.introducing_macro(span),
        ) {
            (Some(_), Some(origin)) => diagnostic
                .with_note(format!("in this expansion of `{}`", origin.name))
                .with_label(ExpandProblems::macro_call(span)),
            _ => diagnostic,
        }
    }

    fn unbound_with_suggestion(
        &mut self,
        symbol: &Symbol,
        namespace: Namespace,
        span: Span,
    ) -> Diagnostic {
        if self.name_context.latest_call.is_on_trial() {
            return ExpandProblems::unbound(symbol.name(), namespace, span, None);
        }
        let mut terms =
            ForeignNames::new(&self.modules, &self.tables.module_notes, self.bindings())
                .terms(symbol, namespace);
        if terms.is_empty() {
            let similar = SimilarNames::new(&self.modules, self.bindings(), self.current_module)
                .closest(symbol, namespace);
            return ExpandProblems::unbound(symbol.name(), namespace, span, similar);
        }
        if self.phase == Phase::CompileTime && namespace == Namespace::Value {
            let written = self.name_context.use_of(symbol, span);
            terms.retain(|term| MacroCodeTrial::new(self, &written).runs(term.shared_name()));
        }
        let unbound = ExpandProblems::unbound(symbol.name(), namespace, span, None);
        match ForeignNameHint::new(terms) {
            Some(hint) => hint.added_to(unbound, span),
            None => unbound,
        }
    }

    pub(super) fn definition_module(&self, binding: BindingId) -> Option<ModuleId> {
        self.bindings().definition_module(binding)
    }
}
