use super::derive_declaration::DeriveDeclaration;
use super::derived_traits::DerivedTraits;
use crate::core::{CoreModule, Item, ItemKind};
use crate::expand::Program;
use crate::ownership::InPlaceChanges;
use crate::types::{InferableDerives, TypedProgram};

pub struct DeclaredDerives<'p> {
    program: &'p Program,
    declared: &'p TypedProgram,
}

impl<'p> DeclaredDerives<'p> {
    pub fn new(program: &'p Program, declared: &'p TypedProgram) -> Self {
        Self { program, declared }
    }

    pub fn candidates(&self) -> Vec<DeriveDeclaration> {
        let written = self.written();
        if written.is_empty() {
            return written;
        }
        let inferable = self.inferable();
        let changed = InPlaceChanges::of(self.declared);
        let derived = DerivedTraits::new(self.declared);
        written
            .into_iter()
            .map(|form| DeriveDeclaration {
                needs_trial: form.listed.iter().all(|listed| inferable.gives(*listed))
                    && !changed.contains(&form.target)
                    && !derived.is_copy(form.target),
                ..form
            })
            .collect()
    }

    pub fn inferable(&self) -> InferableDerives {
        let structural = self.declared.declarations.traits().structural();
        InferableDerives::of(&self.program.modules, structural)
    }

    fn written(&self) -> Vec<DeriveDeclaration> {
        self.program
            .project_modules()
            .flat_map(|module| {
                module
                    .items
                    .iter()
                    .filter(|item| self.is_written(item))
                    .filter_map(|item| Self::declaration(module, item))
            })
            .collect()
    }

    fn declaration(module: &CoreModule, item: &Item) -> Option<DeriveDeclaration> {
        let ItemKind::Derive(target, _, listed) = &item.kind else {
            return None;
        };
        Some(DeriveDeclaration {
            target: *target,
            module: module.path.clone(),
            span: item.span,
            listed: listed.iter().map(|(listed, _)| *listed).collect(),
            needs_trial: false,
        })
    }

    fn is_written(&self, item: &Item) -> bool {
        self.program
            .call_origins
            .introducing_macro(item.span)
            .is_none()
    }
}
