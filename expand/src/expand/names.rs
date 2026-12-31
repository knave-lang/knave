mod foreign_names;
mod name_context;
mod similar_names;
mod unbound_name;
mod written_use;

use super::Expander;
use super::binder_site::BinderSite;
use super::context::DefinitionContext;
use super::form_records::reach_record::{Defined, Imported, ImportedName, Used};
use super::form_records::recorded_inputs::BoundName;
use super::hidden_kernel_type::HiddenKernelType;
use super::imported_members::{ImportedMembers, MemberTables};
use super::macro_call_lookup::MacroCallLookup;
use super::namespace_problems::NamespaceProblems;
use super::problems::ExpandProblems;
use crate::core::{BindingId, BindingInfo, BindingKind, ImportedBindings, ModuleId, Namespace};
use crate::diagnostic::Diagnostic;
use crate::interpret::Warnings;
use crate::reader::{Form, Symbol};
use crate::scope::{Phase, Resolution};
use crate::source::Span;
pub(super) use name_context::NameContext;
use unbound_name::UnboundName;
pub(super) use written_use::WrittenUse;

impl Expander<'_> {
    pub(super) fn resolve_use(
        &mut self,
        symbol: &Symbol,
        namespace: Namespace,
        span: Span,
    ) -> Result<BindingId, Diagnostic> {
        match self
            .tables
            .table
            .resolve_use(symbol, namespace, self.context.phase)
        {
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
        let binding = self.define(binder, namespace, kind, self.context.phase, context)?;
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

    pub(super) fn import_name(
        &mut self,
        target: ModuleId,
        symbol: &Symbol,
        span: Span,
    ) -> Result<Option<ImportedBindings>, Diagnostic> {
        let found = Namespace::IMPORTED
            .map(|namespace| self.modules.get(target).exported(symbol.name(), namespace));
        let Some(bindings) = ImportedBindings::found(found) else {
            return Ok(None);
        };
        self.note_import(target, symbol, found);
        let tables = MemberTables::new(&self.tables.bindings, &self.tables.trait_methods);
        let members = ImportedMembers::new(self.modules.get(target), tables);
        let members = members.of(symbol.name(), bindings).into_iter();
        let members = members.map(|(name, binding)| {
            let member = Symbol::with_scopes(name, symbol.scopes().clone());
            (member, Namespace::Value, binding)
        });
        let exported = Namespace::IMPORTED.into_iter().zip(found);
        let exported =
            exported.filter_map(|(namespace, binding)| Some((symbol.clone(), namespace, binding?)));
        self.bind_every_import(exported.chain(members), span)?;
        Ok(Some(bindings))
    }

    fn note_import(
        &mut self,
        module: ModuleId,
        symbol: &Symbol,
        found: [Option<BindingId>; Namespace::IMPORTED.len()],
    ) {
        for binding in found.into_iter().flatten() {
            let name = symbol.shared_name();
            let imported = Imported::Name(ImportedName {
                module,
                name,
                binding,
            });
            self.records.reach.note(Used::Import(imported));
        }
    }

    fn bind_every_import(
        &mut self,
        imports: impl Iterator<Item = (Symbol, Namespace, BindingId)>,
        span: Span,
    ) -> Result<(), Diagnostic> {
        let bound: Vec<_> = imports
            .map(|(symbol, namespace, binding)| self.bind_import(&symbol, namespace, binding, span))
            .collect();
        bound.into_iter().collect()
    }

    fn bind_import(
        &mut self,
        symbol: &Symbol,
        namespace: Namespace,
        binding: BindingId,
        span: Span,
    ) -> Result<(), Diagnostic> {
        self.records.inputs.note_bound(span, || {
            Some(BoundName {
                name: symbol.shared_name(),
                namespace,
                span,
            })
        });
        self.records.reach.define(Defined::Import(binding));
        self.bind_over_failed(symbol, namespace, binding, Phase::Runtime)
            .inspect_err(|existing| self.records.reach.define(Defined::Global(*existing)))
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
            self.reports
                .problems
                .report_warning(hidden.at_import(&reach));
        }
        Ok(())
    }

    fn note_bound(&mut self, binder: &Form, namespace: Namespace) {
        let tables = &self.tables;
        self.records.inputs.note_bound(binder.span(), || {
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
        if kind.defining_module().is_some() {
            self.records.reach.define(Defined::Global(binding));
        }
        self.bind_over_failed(symbol, namespace, binding, phase)
            .inspect_err(|existing| {
                self.records.reach.define(Defined::Global(*existing));
                self.remember_duplicate_definition(symbol, binding);
            })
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
            self.reports
                .problems
                .report_warning(hidden.at_definition(&reach));
        }
        Ok(binding)
    }

    fn remember_duplicate_definition(&mut self, symbol: &Symbol, binding: BindingId) {
        if let Some(module) = self.definition_module(binding) {
            self.failed.duplicates.remember(module, symbol);
        }
    }

    pub(super) fn unbound(
        &mut self,
        symbol: &Symbol,
        namespace: Namespace,
        span: Span,
    ) -> Diagnostic {
        self.records.reach.note(Used::Unbound(symbol.name()));
        let definition = self.introduced_name(span, symbol.name());
        let primary = definition.unwrap_or(span);
        let diagnostic =
            UnboundName::new(symbol, namespace, primary).reported_with_suggestion(self);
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

    pub(super) fn definition_module(&self, binding: BindingId) -> Option<ModuleId> {
        self.bindings().definition_module(binding)
    }
}
