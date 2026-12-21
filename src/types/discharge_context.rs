use super::bounds::BoundOrigins;
use super::field_bound_problems::FieldBoundProblems;
use super::obligations::{
    MissingTraitExplanation, ObligationPass, OpenItemExplanation, SolverEvent,
};
use super::row_settlement::RowSettlement;
use super::ty::{Bound, Type};
use super::unifier::Obligation;
use super::unproven_bound_sources::UnprovenBoundSources;
use crate::diagnostic::Diagnostic;
use crate::source::Span;

pub(super) trait DischargeContext {
    fn solve_obligations(&mut self, pass: ObligationPass) -> Vec<SolverEvent>;
    fn take_obligations(&mut self) -> Vec<Obligation>;
    fn defer(&mut self, obligation: Obligation);
    fn record_structural_use(&mut self, bound: &Bound, implementor: &Type, span: Span);
    fn unproven_bound_sources(&self) -> UnprovenBoundSources<'_>;
    fn row_settlement(&self) -> RowSettlement<'_>;
    fn missing_trait_explanation(&self) -> MissingTraitExplanation<'_>;
    fn open_item_explanation(&self) -> OpenItemExplanation<'_>;
    fn hold_open_read(&mut self, problems: FieldBoundProblems, read: String, origins: BoundOrigins);
    fn report(&mut self, diagnostic: Diagnostic);
}
