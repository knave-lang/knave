use rustc_hash::FxHashSet;

use super::discharge_context::DischargeContext;
use super::discharge_rechecks::DischargeRechecks;
use super::obligation_pass::ObligationPass;
use super::obligation_queue::ObligationQueue;
use super::unproven_bound_sources::UnprovenBoundSources;
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::access::{
    BindingAccess, DeclarationAccess, DeferralAccess, FactAccess, FormContext, GenericAccess,
    RecordAccess, ReportAccess, SchemeAccess, SubstitutionAccess,
};
use crate::types::bounds::{BoundOriginProblems, BoundOrigins, MissingRead};
use crate::types::fields::{FieldBoundProblems, FieldReadSelection};
use crate::types::forms::{
    KeyBorrowCheck, MissingTraitReports, TypeUnification, UnknownResolution,
};
use crate::types::obligations::{
    MissingTrait, MissingTraitExplanation, ObligationScheduler, OpenItemExplanation, RowSettlement,
    SolverEvent,
};
use crate::types::problems::TypeProblems;
use crate::types::schemes::{GeneralizedParameters, SignatureNames};
use crate::types::traits::{AssociatedValueCheck, StructuralTraitPass};
use crate::types::ty::{Bound, GenericId, Type, TypeVar};
use crate::types::unification::DeferredEquality;

pub(in crate::types) struct ObligationDischarge<'c, C> {
    context: &'c mut C,
}

impl<'c, C> ObligationDischarge<'c, C>
where
    C: DischargeContext + DischargeRechecks + TypeUnification + UnknownResolution,
{
    pub(in crate::types) fn new(context: &'c mut C) -> Self {
        Self { context }
    }

    pub(in crate::types) fn discharge_obligations(&mut self, pass: ObligationPass) {
        self.recheck_deferred();
        let events = self.context.solve_obligations(pass);
        self.settle_events(events);
    }

    pub(in crate::types) fn discharge_linked(&mut self, open: FxHashSet<TypeVar>) {
        self.recheck_deferred();
        let events = self.context.solve_linked_obligations(open);
        self.settle_events(events);
    }

    fn recheck_deferred(&mut self) {
        AssociatedValueCheck::new(self.context).recheck_deferred_equalities();
        self.context.recheck_key_borrows();
    }

    fn settle_events(&mut self, events: Vec<SolverEvent>) {
        for event in events {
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
                } => self.settle_unproven_bound(generic, bound, span),
            }
        }
    }

    pub(in crate::types) fn report_open_items(&mut self, parameters: &GeneralizedParameters<'_>) {
        for obligation in self.context.obligations().take() {
            let explained = (self.context.open_item_explanation()).explain(&obligation, parameters);
            match explained {
                Some(diagnostic) => self.context.report(diagnostic),
                None => self.context.obligations().leave_undecided(obligation),
            }
        }
    }

    pub(in crate::types) fn report_missing_trait(
        &mut self,
        bound: &Bound,
        implementor: &Type,
        span: Span,
    ) {
        let shown_argument = self.context.row_settlement().shown_argument(bound);
        self.report_missing(MissingTrait {
            bound,
            implementor,
            span,
            shown_argument,
        });
    }

    fn settle_unproven_bound(&mut self, generic: GenericId, bound: Bound, span: Span) {
        let sources = self.context.unproven_bound_sources();
        if sources.signature_names.declare(generic) {
            self.report_unproven_bound(generic, bound, span);
        } else {
            self.context.infer_bound(generic, bound);
        }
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

impl<C> DischargeContext for C
where
    C: SchemeAccess
        + BindingAccess
        + DeclarationAccess
        + DeferralAccess
        + FactAccess
        + GenericAccess
        + RecordAccess
        + ReportAccess
        + SubstitutionAccess,
{
    fn solve_obligations(&mut self, pass: ObligationPass) -> Vec<SolverEvent> {
        let obligations = ObligationScheduler::new(self.unifier_mut()).take_due(pass);
        self.obligation_solver(pass).discharge_all(obligations)
    }

    fn solve_linked_obligations(&mut self, open: FxHashSet<TypeVar>) -> Vec<SolverEvent> {
        let obligations = ObligationScheduler::new(self.unifier_mut()).take_linked(open);
        (self.obligation_solver(ObligationPass::Deferring)).discharge_all(obligations)
    }

    fn obligations(&mut self) -> &mut ObligationQueue {
        self.unifier_mut().obligations()
    }

    fn record_structural_use(&mut self, bound: &Bound, implementor: &Type, span: Span) {
        StructuralTraitPass::new(self).record_structural_use(bound, implementor, span);
    }

    fn unproven_bound_sources(&self) -> UnprovenBoundSources<'_> {
        let environment = self.schemes();
        UnprovenBoundSources {
            declarations: self.declarations(),
            bindings: self.bindings(),
            unifier: self.unifier(),
            display: self.passing_tables().display(),
            projection_check: &self.deferred().projection_check,
            signature_names: SignatureNames::new(
                &environment.schemes,
                &environment.component,
                self.generics(),
            ),
        }
    }

    fn row_settlement(&self) -> RowSettlement<'_> {
        RowSettlement::new(self.unifier(), &self.declarations().traits().table)
    }

    fn missing_trait_explanation(&self) -> MissingTraitExplanation<'_> {
        MissingTraitExplanation::new(self.explanation_sources())
    }

    fn open_item_explanation(&self) -> OpenItemExplanation<'_> {
        OpenItemExplanation::new(self.unifier(), self.explanation_sources())
    }

    fn infer_bound(&mut self, generic: GenericId, bound: Bound) {
        if let Some(mut param) = self.generics().param(generic).cloned() {
            let bounds = param.bounds.iter().cloned().chain([bound]).collect();
            self.generic_declarations().redeclare(&mut param, bounds);
        }
    }

    fn hold_open_read(
        &mut self,
        problems: FieldBoundProblems,
        read: String,
        origins: BoundOrigins,
    ) {
        (self.deferred_mut().open_annotations).hold(problems, read, origins);
    }

    fn report(&mut self, diagnostic: Diagnostic) {
        self.reports_mut().diagnostics.push(diagnostic);
    }
}

impl<C: FormContext> DischargeRechecks for C {
    fn take_deferred_equalities(&mut self) -> Vec<DeferredEquality> {
        std::mem::take(self.unifier_mut().deferred_equalities())
    }

    fn plain_mismatch(&mut self, expected: &Type, found: &Type, span: Span) -> Diagnostic {
        self.unification().plain_mismatch(expected, found, span)
    }

    fn recheck_key_borrows(&mut self) {
        for borrow in std::mem::take(&mut self.deferred_mut().borrows.of_keys) {
            KeyBorrowCheck::new(self).check_undecided(&borrow);
        }
    }
}
