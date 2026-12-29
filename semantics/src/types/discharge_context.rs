use rustc_hash::FxHashSet;

use super::bounds::BoundOrigins;
use super::fields::FieldBoundProblems;
use super::obligations::{
    MissingTraitExplanation, ObligationPass, ObligationQueue, OpenItemExplanation, SolverEvent,
};
use super::row_settlement::RowSettlement;
use super::ty::{Bound, GenericId, Type, TypeVar};
use super::unproven_bound_sources::UnprovenBoundSources;
use crate::diagnostic::Diagnostic;
use crate::source::Span;

pub(super) trait DischargeContext {
    fn solve_obligations(&mut self, pass: ObligationPass) -> Vec<SolverEvent>;
    fn solve_linked_obligations(&mut self, open: FxHashSet<TypeVar>) -> Vec<SolverEvent>;
    fn obligations(&mut self) -> &mut ObligationQueue;
    fn record_structural_use(&mut self, bound: &Bound, implementor: &Type, span: Span);
    fn unproven_bound_sources(&self) -> UnprovenBoundSources<'_>;
    fn row_settlement(&self) -> RowSettlement<'_>;
    fn missing_trait_explanation(&self) -> MissingTraitExplanation<'_>;
    fn open_item_explanation(&self) -> OpenItemExplanation<'_>;
    fn infer_bound(&mut self, generic: GenericId, bound: Bound);
    fn hold_open_read(&mut self, problems: FieldBoundProblems, read: String, origins: BoundOrigins);
    fn report(&mut self, diagnostic: Diagnostic);
}
