use super::Expander;
use super::binder_introductions::BinderIntroductions;
use super::binder_site::BinderSite;
use super::context::DefinitionContext;
use super::hidden_kernel_type::HiddenKernelType;
use super::macro_call_lookup::MacroCallLookup;
use super::namespace_problems::NamespaceProblems;
use super::problems::ExpandProblems;
use super::recorded_inputs::BoundName;
use crate::core::{BindingId, BindingInfo, BindingKind, ModuleId, Namespace};
use crate::diagnostic::Diagnostic;
use crate::diagnostic::SimilarName;
use crate::interpret::Warnings;
use crate::reader::{Form, Symbol};
use crate::scope::{Phase, Resolution};
use crate::source::Span;

impl Expander<'_> {
    pub(super) fn resolve_use(
        &self,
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
            BinderIntroductions::new(
                self.tables.scopes.introductions(),
                &mut self.tables.bindings,
            )
            .note(binding, binder);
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
        self.note_global(binding, binder);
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

    pub(super) fn unbound(&self, symbol: &Symbol, namespace: Namespace, span: Span) -> Diagnostic {
        let candidates: Vec<_> = self
            .bindings()
            .visible_named_like(symbol, namespace)
            .into_iter()
            .filter(|(name, binding)| self.is_public(name, namespace, *binding))
            .map(|(name, _)| name)
            .collect();
        let similar = SimilarName::closest(symbol.name(), &candidates);
        let definition = self.introduced_name(span, symbol.name());
        let primary = definition.unwrap_or(span);
        let diagnostic = ExpandProblems::unbound(symbol.name(), namespace, primary, similar);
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

    fn is_public(&self, name: &str, namespace: Namespace, binding: BindingId) -> bool {
        match self.definition_module(binding) {
            Some(module) if Some(module) != self.current_module => {
                self.modules.get(module).exported(name, namespace) == Some(binding)
            }
            _ => true,
        }
    }

    pub(super) fn definition_module(&self, binding: BindingId) -> Option<ModuleId> {
        self.bindings().definition_module(binding)
    }
}
