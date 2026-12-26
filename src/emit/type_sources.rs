use super::computed_sources::ComputedSources;
use super::fixity::Fixity;
use super::generic_callees::GenericCallees;
use super::instantiation_progress::InstantiationProgress;
use super::type_origins::TypeOrigins;
use super::unvisited_locals::UnvisitedLocals;
use super::waiting_locals::WaitingLocals;
use crate::core::BindingId;
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct TypeSources<'l> {
    origins: TypeOrigins<'l>,
    unvisited: &'l UnvisitedLocals,
    waiting: &'l WaitingLocals,
    progress: &'l InstantiationProgress,
}

impl<'l> TypeSources<'l> {
    pub(super) fn new(
        callees: &'l GenericCallees<'l>,
        unvisited: &'l UnvisitedLocals,
        (waiting, progress): (&'l WaitingLocals, &'l InstantiationProgress),
    ) -> Self {
        Self {
            origins: TypeOrigins::new(callees),
            unvisited,
            waiting,
            progress,
        }
    }

    pub(super) fn fixity_of(&self, local: BindingId) -> Option<Fixity> {
        let held = self.waiting.instantiations_of(local);
        if held.is_empty() && self.waiting.sources_of(local).is_none() {
            return self.unvisited.fixity_of(local);
        }
        let computed = self.computed_by(local).fixity();
        Some(self.progress.fixity_among(&held).max(computed))
    }

    pub(super) fn of(&self, value: &TypedExpr) -> ComputedSources {
        if let TypedExprKind::Leaf(TypedLeaf::Local(local)) = value.kind {
            return self.of_local(local);
        }
        if let Some(sources) = self.waiting.sources_of_operation(value.span) {
            return self.still_open(sources);
        }
        (self.origins.of(value).into_iter())
            .map(|origin| self.of(origin))
            .fold(ComputedSources::default(), ComputedSources::joined)
    }

    pub(super) fn hold_an_open_local(&self, value: &TypedExpr) -> bool {
        if let TypedExprKind::Leaf(TypedLeaf::Local(local)) = value.kind {
            return (self.fixity_of(local)).is_some_and(|fixity| fixity > Fixity::FallbackLiteral);
        }
        if let Some(sources) = self.waiting.sources_of_operation(value.span) {
            return self.still_open(sources).fixity() == Fixity::Derived;
        }
        (self.origins.of(value).into_iter()).any(|origin| self.hold_an_open_local(origin))
    }

    fn of_local(&self, local: BindingId) -> ComputedSources {
        let held = (self.progress).sources_among(self.waiting.instantiations_of(local));
        self.computed_by(local).joined(held)
    }

    fn computed_by(&self, local: BindingId) -> ComputedSources {
        (self.waiting.sources_of(local))
            .map(|sources| self.still_open(sources))
            .unwrap_or_default()
    }

    fn still_open(&self, sources: &ComputedSources) -> ComputedSources {
        (sources.clone()).retained(|source| self.progress.is_open(source))
    }
}
