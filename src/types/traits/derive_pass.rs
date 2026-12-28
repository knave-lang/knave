use rustc_hash::{FxHashMap, FxHashSet};

use super::blocked_derive::BlockedDerive;
use super::derive_candidate::DeriveCandidate;
use super::derive_catalog::DeriveCatalog;
use super::derive_listings::DeriveListings;
use super::derive_pass_sources::DerivePassSources;
use super::derive_rules::DeriveRules;
use super::derive_source::DeriveSource;
use super::derive_target::DeriveTarget;
use crate::core::{BindingArena, BindingId, CoreModule, ItemKind};
use crate::diagnostic::Diagnostics;
use crate::source::Span;
use crate::types::declarations::{Declarations, DeclaredTraits, GenericDeclarations};
use crate::types::definition_kind::DefinitionKind;
use crate::types::display::NameDisplay;
use crate::types::display::TypeDisplay;
use crate::types::generic_registry::GenericRegistry;
use crate::types::obligations::Implementor;
use crate::types::passing::ParameterNames;
use crate::types::problems::TypeProblems;
use crate::types::ty::{Bound, GenericParam, Scheme, Type};
use crate::types::unifier::Unifier;
use crate::types::written_derive::WrittenDerive;

pub(in crate::types) struct DerivePass<'a> {
    declarations: &'a mut Declarations,
    bindings: &'a BindingArena,
    generics: &'a mut GenericRegistry,
    unifier: &'a mut Unifier,
    changed_structs: &'a FxHashSet<BindingId>,
    diagnostics: &'a mut Diagnostics,
}

impl<'a> DerivePass<'a> {
    pub(in crate::types) fn new(sources: DerivePassSources<'a>) -> Self {
        Self {
            declarations: sources.declarations,
            bindings: sources.bindings,
            generics: sources.generics,
            unifier: sources.unifier,
            changed_structs: sources.changed_structs,
            diagnostics: sources.diagnostics,
        }
    }

    pub(in crate::types) fn register(mut self, modules: &[CoreModule]) {
        let targets = DeriveTarget::all(modules);
        let catalog = DeriveCatalog::of(modules, &self.declarations.traits().structural);
        let written = self.written_derives(modules, &catalog);
        let listings = DeriveListings::new(&catalog, written);
        let mut candidates = self.add_derive_candidates(&targets, &catalog, &listings);
        self.remove_blocked_derives(&mut candidates);
        self.record_derives(&candidates, &catalog);
    }

    fn written_derives(
        &mut self,
        modules: &[CoreModule],
        catalog: &DeriveCatalog,
    ) -> FxHashMap<BindingId, WrittenDerive> {
        let mut written: FxHashMap<BindingId, WrittenDerive> = FxHashMap::default();
        for item in modules.iter().flat_map(|module| &module.items) {
            let ItemKind::Derive(struct_binding, name_span, traits) = &item.kind else {
                continue;
            };
            if self.declarations.types().enums.is_rust(*struct_binding) {
                let enum_name = self.shown_name(*struct_binding);
                self.diagnostics
                    .push(TypeProblems::derive_on_rust_type(&enum_name, *name_span));
                continue;
            }
            if let Some(first) = written.get(struct_binding) {
                let struct_name = self.shown_name(*struct_binding);
                self.diagnostics.push(TypeProblems::duplicate_derive(
                    &struct_name,
                    item.span,
                    first.span,
                ));
                continue;
            }
            let listed = traits
                .iter()
                .copied()
                .filter(|(trait_binding, span)| {
                    self.accepts_derive(*trait_binding, *span, catalog)
                        && !self.report_derived_written_impl(*struct_binding, *trait_binding, *span)
                })
                .collect();
            let derives = self.declarations.builder().derives();
            derives.mark_written_derive(*struct_binding, item.span);
            written.insert(
                *struct_binding,
                WrittenDerive {
                    span: item.span,
                    traits: listed,
                },
            );
        }
        written
    }

    fn accepts_derive(
        &mut self,
        trait_binding: BindingId,
        span: Span,
        catalog: &DeriveCatalog,
    ) -> bool {
        if catalog.accepts(trait_binding) {
            return true;
        }
        let names = catalog.names(self.bindings);
        let trait_name = self.bindings.get(trait_binding).name().to_string();
        self.diagnostics
            .push(TypeProblems::not_derivable(&trait_name, &names, span));
        false
    }

    fn add_derive_candidates(
        &mut self,
        targets: &[DeriveTarget],
        catalog: &DeriveCatalog,
        listings: &DeriveListings,
    ) -> Vec<DeriveCandidate> {
        let mut candidates = Vec::new();
        for entry in catalog.entries() {
            for target in targets {
                if self.declarations.types().enums.is_rust(target.binding) {
                    continue;
                }
                let source = self.derive_rules().source(target.binding, *entry, listings);
                let Some(source) = source else {
                    continue;
                };
                let implementor =
                    self.derived_implementor(target.binding, target.arity, entry.binding);
                let derives = self.declarations.builder().derives();
                derives.add_implementor(entry.binding, implementor);
                candidates.push(DeriveCandidate {
                    binding: target.binding,
                    kind: target.kind,
                    trait_binding: entry.binding,
                    source,
                });
            }
        }
        candidates
    }

    fn report_derived_written_impl(
        &mut self,
        head: BindingId,
        trait_binding: BindingId,
        listed: Span,
    ) -> bool {
        let Some(written) = self.declared_traits().written_impl(trait_binding, head) else {
            return false;
        };
        let trait_name = self.bindings.get(trait_binding).name().to_string();
        let implementor = self.display().show(&written.implementor);
        let diagnostic = TypeProblems::second_impl(
            &implementor,
            &trait_name,
            written.implementor_span,
            TypeProblems::derive_lists(listed, &trait_name),
        );
        self.diagnostics.push(diagnostic);
        true
    }

    fn remove_blocked_derives(&mut self, candidates: &mut Vec<DeriveCandidate>) {
        loop {
            let blocked = self.derive_rules().blocked(candidates);
            if blocked.is_empty() {
                break;
            }
            for derive in blocked {
                let candidate = derive.candidate;
                let derives = self.declarations.builder().derives();
                derives.remove_implementor(candidate.trait_binding, candidate.binding);
                candidates.retain(|kept| {
                    (kept.binding, kept.trait_binding)
                        != (candidate.binding, candidate.trait_binding)
                });
                self.report_blocked_derive(derive);
            }
        }
    }

    fn report_blocked_derive(&mut self, derive: BlockedDerive) {
        match derive.candidate.source {
            DeriveSource::Listed(span) => self.report_listed_block(&derive, span),
            DeriveSource::Inferred => {
                let derives = self.declarations.builder().derives();
                derives.record_block(derive.candidate, derive.field, derive.ty);
            }
        }
    }

    fn report_listed_block(&mut self, derive: &BlockedDerive, span: Span) {
        let display = self.display();
        let candidate = derive.candidate;
        let name = &self.shown_name(candidate.binding);
        let trait_name = self.bindings.get(candidate.trait_binding).name();
        let field = &derive.field;
        let shown = display.show(&derive.ty);
        let diagnostic = match candidate.kind {
            DefinitionKind::Struct => {
                TypeProblems::blocked_derive(name, trait_name, field, &shown, span)
            }
            DefinitionKind::Enum => {
                TypeProblems::blocked_enum_derive(name, trait_name, field, &shown, span)
            }
        };
        self.diagnostics.push(diagnostic);
    }

    fn record_derives(&mut self, candidates: &[DeriveCandidate], catalog: &DeriveCatalog) {
        for candidate in candidates {
            let written_name = catalog.written_name(candidate.trait_binding);
            let derives = self.declarations.builder().derives();
            derives.record_derive(candidate, written_name);
        }
    }

    fn derived_implementor(
        &mut self,
        binding: BindingId,
        arity: usize,
        derived: BindingId,
    ) -> Implementor {
        let params: Vec<GenericParam> = (0..arity)
            .map(|position| {
                self.generic_declarations()
                    .declare(&ParameterNames::at(position), vec![Bound::plain(derived)])
            })
            .collect();
        let arguments = params.iter().map(|param| Type::Generic(param.id)).collect();
        Implementor {
            scheme: Scheme {
                lifetimes: Vec::new(),
                params,
                body: Type::Named(binding, arguments),
            },
            argument: None,
        }
    }

    fn derive_rules(&self) -> DeriveRules<'_> {
        DeriveRules::of(self.declarations, self.changed_structs)
    }

    fn declared_traits(&self) -> DeclaredTraits<'_> {
        DeclaredTraits::new(self.declarations.traits())
    }

    fn shown_name(&self, declared: BindingId) -> String {
        NameDisplay::new(self.bindings).show(declared)
    }

    fn display(&self) -> TypeDisplay<'_> {
        TypeDisplay::of_declarations(self.bindings, self.generics.params(), self.declarations)
    }

    fn generic_declarations(&mut self) -> GenericDeclarations<'_> {
        GenericDeclarations::new(self.generics, self.unifier)
    }
}
