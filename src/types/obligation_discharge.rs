use super::associated::AssociatedValueCheck;
use super::bounds::BoundOriginProblems;
use super::discharge_context::DischargeContext;
use super::discharge_rechecks::DischargeRechecks;
use super::fields::{FieldBoundProblems, FieldReadSelection};
use super::forms::{MissingTraitReports, TypeUnification, UnknownResolution};
use super::generalized_parameters::GeneralizedParameters;
use super::missing_read::MissingRead;
use super::obligations::{MissingTrait, ObligationPass, SolverEvent};
use super::problems::TypeProblems;
use super::ty::{Bound, GenericId, Type};
use crate::source::Span;

pub(super) struct ObligationDischarge<'c, C> {
    context: &'c mut C,
}

impl<'c, C> ObligationDischarge<'c, C>
where
    C: DischargeContext + DischargeRechecks + TypeUnification + UnknownResolution,
{
    pub(super) fn new(context: &'c mut C) -> Self {
        Self { context }
    }

    pub(super) fn discharge_obligations(&mut self, pass: ObligationPass) {
        AssociatedValueCheck::new(self.context).recheck_deferred_equalities();
        self.context.recheck_key_borrows();
        for event in self.context.solve_obligations(pass) {
            match event {
                SolverEvent::MissingTrait {
                    bound,
                    implementor,
                    span,
                    shown_argument,
                } => self.report_missing(MissingTrait {
                    bound: &bound,
                    implementor: &implementor,
                    span,
                    shown_argument,
                }),
                SolverEvent::StructuralUse {
                    bound,
                    implementor,
                    span,
                } => self
                    .context
                    .record_structural_use(&bound, &implementor, span),
                SolverEvent::UnprovenBound {
                    generic,
                    bound,
                    span,
                } => self.report_unproven_bound(generic, bound, span),
            }
        }
    }

    pub(super) fn report_open_items(&mut self, parameters: &GeneralizedParameters<'_>) {
        for obligation in self.context.obligations().take() {
            let explained = (self.context.open_item_explanation()).explain(&obligation, parameters);
            match explained {
                Some(diagnostic) => self.context.report(diagnostic),
                None => self.context.obligations().defer(obligation),
            }
        }
    }

    pub(super) fn report_missing_trait(&mut self, bound: &Bound, implementor: &Type, span: Span) {
        let shown_argument = self.context.row_settlement().shown_argument(bound);
        self.report_missing(MissingTrait {
            bound,
            implementor,
            span,
            shown_argument,
        });
    }

    fn report_unproven_bound(&mut self, generic: GenericId, bound: Bound, span: Span) {
        let sources = self.context.unproven_bound_sources();
        let projections = sources.declarations.traits().table.projections();
        if sources
            .projection_check
            .has_written_projection_on(generic, bound.binding, projections)
        {
            return;
        }
        let generic_name = sources.display.show(&Type::Generic(generic));
        let reported = sources
            .declarations
            .traits()
            .table
            .inclusions()
            .innermost(bound.binding);
        let trait_name = sources.bindings.get(reported).name();
        let table = &sources.declarations.traits().table;
        let read =
            (bound.argument.as_ref()).filter(|_| FieldReadSelection::reads_field(table, &bound));
        let taken = sources.signature_names.of(generic);
        let missing = (read.map(|read| sources.unifier.resolve(read)))
            .map(|read| MissingRead::of(&read, &sources.display, &taken));
        let problems = FieldBoundProblems::new(trait_name, &generic_name, span);
        let diagnostic = match missing {
            Some(MissingRead::Open(read)) => {
                return self.context.hold_open_read(problems, read, bound.origins);
            }
            Some(known) => problems.missing(&known),
            None => TypeProblems::missing_bound(trait_name, &generic_name, span),
        };
        self.context
            .report(BoundOriginProblems::annotate(diagnostic, &bound.origins));
    }

    fn report_missing(&mut self, missing: MissingTrait<'_>) {
        let diagnostic = self.context.missing_trait_explanation().explain(missing);
        self.context.report(diagnostic);
    }
}

impl<C: DischargeContext + DischargeRechecks + TypeUnification + UnknownResolution>
    MissingTraitReports for C
{
    fn report_missing_trait(&mut self, bound: &Bound, implementor: &Type, span: Span) {
        ObligationDischarge::new(self).report_missing_trait(bound, implementor, span);
    }
}
