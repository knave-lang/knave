use super::bounds::BoundOrigins;
use super::field_bound_problems::FieldBoundProblems;
use super::literal_settlement::LiteralSettlement;
use super::obligations::{MissingTraitExplanation, ObligationPass, SolverEvent};
use super::ty::{Bound, Type};
use super::unproven_bound_sources::UnprovenBoundSources;
use crate::diagnostic::Diagnostic;
use crate::source::Span;

pub(super) trait DischargeContext {
    fn recheck_deferred_equalities(&mut self);
    fn solve_obligations(&mut self, pass: ObligationPass) -> Vec<SolverEvent>;
    fn record_structural_use(&mut self, bound: &Bound, implementor: &Type, span: Span);
    fn unproven_bound_sources(&self) -> UnprovenBoundSources<'_>;
    fn literal_settlement(&self) -> LiteralSettlement<'_>;
    fn missing_trait_explanation(&self) -> MissingTraitExplanation<'_>;
    fn hold_open_read(&mut self, problems: FieldBoundProblems, read: String, origins: BoundOrigins);
    fn report(&mut self, diagnostic: Diagnostic);
}
