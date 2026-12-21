use rustc_hash::FxHashSet;

use super::derive_declaration::DeriveDeclaration;
use super::derived_traits::DerivedTraits;
use crate::core::{BindingId, CoreModule, Item, ItemKind};
use crate::expand::Program;
use crate::ownership::InPlaceChanges;
use crate::source::Span;
use crate::types::{InferableDerives, TypedProgram};

pub struct DeclaredDerives<'p> {
    program: &'p Program,
    declared: &'p TypedProgram,
}

struct WrittenForm<'p> {
    module: &'p CoreModule,
    item: &'p Item,
    target: BindingId,
    listed: &'p [(BindingId, Span)],
}

struct TrialNeed<'t> {
    inferable: InferableDerives,
    changed: FxHashSet<BindingId>,
    derived: DerivedTraits<'t>,
}

impl<'p> DeclaredDerives<'p> {
    pub fn new(program: &'p Program, declared: &'p TypedProgram) -> Self {
        Self { program, declared }
    }

    pub fn candidates(&self) -> Vec<DeriveDeclaration> {
        let written = self.written();
        if written.is_empty() {
            return Vec::new();
        }
        let need = TrialNeed {
            inferable: self.inferable(),
            changed: InPlaceChanges::of(self.declared),
            derived: DerivedTraits::new(self.declared),
        };
        written
            .into_iter()
            .map(|form| need.declaration(form))
            .collect()
    }

    pub fn inferable(&self) -> InferableDerives {
        let structural = self.declared.declarations.traits().structural();
        InferableDerives::of(&self.program.modules, structural)
    }

    fn written(&self) -> Vec<WrittenForm<'p>> {
        self.program
            .project_modules()
            .flat_map(|module| {
                module
                    .items
                    .iter()
                    .filter(|item| self.is_written(item))
                    .filter_map(move |item| WrittenForm::of(module, item))
            })
            .collect()
    }

    fn is_written(&self, item: &Item) -> bool {
        self.program
            .call_origins
            .introducing_macro(item.span)
            .is_none()
    }
}

impl<'p> WrittenForm<'p> {
    fn of(module: &'p CoreModule, item: &'p Item) -> Option<Self> {
        let ItemKind::Derive(target, _, listed) = &item.kind else {
            return None;
        };
        Some(Self {
            module,
            item,
            target: *target,
            listed,
        })
    }
}

impl TrialNeed<'_> {
    fn declaration(&self, form: WrittenForm<'_>) -> DeriveDeclaration {
        DeriveDeclaration {
            target: form.target,
            module: form.module.path.clone(),
            span: form.item.span,
            needs_trial: self.needs_trial(&form),
        }
    }

    fn needs_trial(&self, form: &WrittenForm<'_>) -> bool {
        form.listed
            .iter()
            .all(|(listed, _)| self.inferable.gives(*listed))
            && !self.changed.contains(&form.target)
            && !self.derived.is_copy(form.target)
    }
}
