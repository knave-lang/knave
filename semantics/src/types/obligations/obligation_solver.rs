use super::missing_row_decision::MissingRowDecision;
use super::obligation_pass::ObligationPass;
use super::selection::{Requirement, Selection};
use super::solver_event::SolverEvent;
use super::solver_sources::SolverSources;
use super::solver_state::SolverState;
use crate::source::Span;
use crate::types::argument_adoption::ArgumentAdoption;
use crate::types::bounds::{BoundProof, GenericBoundCheck, GenericBoundTables, ImpliedBounds};
use crate::types::boxed_object_bounds::BoxedObjectBounds;
use crate::types::copy::CopyRules;
use crate::types::fields::FieldReadSelection;
use crate::types::obligations::Obligation;
use crate::types::row_settlement::RowSettlement;
use crate::types::ty::{Bound, GenericId, Type};
use crate::types::unifier::Unifier;

pub(in crate::types) struct ObligationSolver<'a> {
    unifier: &'a mut Unifier,
    implied_bounds: &'a mut ImpliedBounds,
    sources: SolverSources<'a>,
    pass: ObligationPass,
    events: Vec<SolverEvent>,
}

impl<'a> ObligationSolver<'a> {
    pub(in crate::types) fn new(
        state: SolverState<'a>,
        sources: SolverSources<'a>,
        pass: ObligationPass,
    ) -> Self {
        Self {
            unifier: state.unifier,
            implied_bounds: state.implied_bounds,
            sources,
            pass,
            events: Vec::new(),
        }
    }

    pub(in crate::types) fn discharge_all(
        mut self,
        obligations: Vec<Obligation>,
    ) -> Vec<SolverEvent> {
        for obligation in obligations {
            self.discharge(obligation);
        }
        self.events
    }

    fn discharge(&mut self, obligation: Obligation) {
        let mut bound = self.unifier.resolve_bound(&obligation.bound);
        let resolved = self.unifier.resolve(&obligation.implementor);
        let traits = &self.sources.declarations.traits().table;
        let implementor = FieldReadSelection::owner(traits, &bound, &resolved).clone();
        let passed =
            resolved.depth_of_references_and_muts() - implementor.depth_of_references_and_muts();
        (bound.origins).replace_reads(|read| read.through(passed));
        match implementor {
            Type::Var(var) => self.unifier.add_bound(var, bound),
            Type::Generic(generic) => self.settle_generic(generic, bound, obligation.site.span),
            _ => self.select_implementor(Obligation {
                bound,
                implementor,
                site: obligation.site,
            }),
        }
    }

    fn settle_generic(&mut self, generic: GenericId, bound: Bound, span: Span) {
        if let BoundProof::Unproven(bound) = self.generic_bound_check().settle(generic, bound, span)
        {
            self.events.push(SolverEvent::UnprovenBound {
                generic,
                bound,
                span,
            });
        }
    }

    fn select_implementor(&mut self, obligation: Obligation) {
        let boxed_objects = BoxedObjectBounds::of(self.sources.declarations);
        if boxed_objects.meets(&obligation.implementor, &obligation.bound) {
            return;
        }
        match (self.row_settlement()).select(&obligation.bound, &obligation.implementor) {
            Selection::Implemented {
                requirements,
                argument,
            } => self.adopt_selection(obligation, requirements, argument),
            Selection::Missing if self.is_copied_as_a_view(&obligation) => {}
            Selection::Missing
                if self
                    .missing_row_decision()
                    .is_final(&obligation.bound, &obligation.implementor) =>
            {
                self.report_missing_trait(
                    &obligation.bound,
                    &obligation.implementor,
                    obligation.site.span,
                )
            }
            Selection::Undecided | Selection::Missing => self.leave_unresolved(obligation),
        }
    }

    fn is_copied_as_a_view(&self, obligation: &Obligation) -> bool {
        let SolverSources {
            declarations,
            generics,
        } = self.sources;
        obligation.implementor.is_held_as_view()
            && obligation.bound.binding == CopyRules::new(declarations, generics).copy_trait()
    }

    fn adopt_selection(
        &mut self,
        obligation: Obligation,
        requirements: Vec<Requirement>,
        argument: Option<Type>,
    ) {
        let Obligation {
            bound,
            implementor,
            site,
            ..
        } = obligation;
        if let Some(argument) = argument {
            let adopted = (self.argument_adoption()).adopt(&bound, &argument, site.span);
            if adopted.is_err() {
                self.report_missing_trait(&bound, &implementor, site.span);
                return;
            }
            self.unifier.obligations().expect_progress_on_undecided();
        }
        self.events.push(SolverEvent::StructuralUse {
            bound: bound.clone(),
            implementor: implementor.clone(),
            span: site.span,
        });
        for requirement in requirements {
            let required = Obligation {
                bound: requirement.bound,
                implementor: requirement.implementor,
                site,
            };
            self.discharge(required);
        }
    }

    fn report_missing_trait(&mut self, bound: &Bound, implementor: &Type, span: Span) {
        let shown_argument = self.row_settlement().shown_argument(bound);
        self.events.push(SolverEvent::MissingTrait {
            bound: bound.clone(),
            implementor: implementor.clone(),
            span,
            shown_argument,
        });
    }

    fn leave_unresolved(&mut self, obligation: Obligation) {
        match self.pass {
            ObligationPass::Deferring => self.unifier.obligations().leave_undecided(obligation),
            ObligationPass::Final => {}
        }
    }

    fn generic_bound_check(&mut self) -> GenericBoundCheck<'_> {
        let tables = GenericBoundTables {
            traits: &self.sources.declarations.traits().table,
            generics: self.sources.generics,
        };
        GenericBoundCheck::new(self.unifier, self.implied_bounds, tables)
    }

    fn argument_adoption(&mut self) -> ArgumentAdoption<'_> {
        ArgumentAdoption::new(self.unifier, &self.sources.declarations.traits().table)
    }

    fn missing_row_decision(&self) -> MissingRowDecision<'_> {
        MissingRowDecision::new(self.unifier, self.pass)
    }

    fn row_settlement(&self) -> RowSettlement<'_> {
        RowSettlement::new(self.unifier, &self.sources.declarations.traits().table)
    }
}

#[cfg(test)]
mod tests {
    use crate::types::obligations::obligation_pass::ObligationPass;
    use crate::types::obligations::obligation_solver_fixture::ObligationSolverFixture as Fixture;

    #[test]
    fn an_open_variable_takes_the_bound() {
        let mut fixture = Fixture::new();
        let var = fixture.var();
        let obligation = fixture.obligation(fixture.trait_bound("display"), var.clone());
        let events = fixture.discharge(vec![obligation], ObligationPass::Final);
        assert!(events.is_empty());
        assert_eq!(fixture.bounds_of(&var).len(), 1);
    }

    #[test]
    fn an_implemented_trait_records_a_structural_use() {
        let mut fixture = Fixture::new();
        let obligation = fixture.obligation(fixture.trait_bound("display"), Fixture::int());
        let events = fixture.discharge(vec![obligation], ObligationPass::Final);
        assert_eq!(Fixture::kinds(&events), ["structural use"]);
    }

    #[test]
    fn a_type_without_the_trait_is_missing_it() {
        let mut fixture = Fixture::new();
        let obligation = fixture.obligation(fixture.trait_bound("display"), fixture.point());
        let events = fixture.discharge(vec![obligation], ObligationPass::Final);
        assert_eq!(Fixture::kinds(&events), ["missing trait"]);
    }

    #[test]
    fn bare_text_is_copied_as_the_view_that_holds_it() {
        let mut fixture = Fixture::new();
        let obligation = fixture.obligation(fixture.trait_bound("copy"), Fixture::text());
        let events = fixture.discharge(vec![obligation], ObligationPass::Final);
        assert!(events.is_empty());
    }

    #[test]
    fn bare_text_is_missing_another_trait_that_it_does_not_implement() {
        let mut fixture = Fixture::new();
        let obligation = fixture.obligation(fixture.trait_bound("clone"), Fixture::text());
        let events = fixture.discharge(vec![obligation], ObligationPass::Final);
        assert_eq!(Fixture::kinds(&events), ["missing trait"]);
    }

    #[test]
    fn a_generic_without_the_bound_leaves_it_unproven() {
        let mut fixture = Fixture::new();
        let generic = fixture.unbounded_generic();
        let obligation = fixture.obligation(fixture.trait_bound("display"), generic);
        let events = fixture.discharge(vec![obligation], ObligationPass::Final);
        assert_eq!(Fixture::kinds(&events), ["unproven bound"]);
    }

    #[test]
    fn a_requirement_of_the_selected_implementor_is_discharged_too() {
        let mut fixture = Fixture::new();
        let points = fixture.vec_of(fixture.point());
        let bound = fixture.trait_bound_with("partial-eq", points.clone());
        let obligation = fixture.obligation(bound, points);
        let events = fixture.discharge(vec![obligation], ObligationPass::Final);
        assert_eq!(
            Fixture::kinds(&events),
            ["structural use", "structural use"]
        );
    }

    #[test]
    fn a_selected_argument_that_does_not_fit_misses_the_trait() {
        let mut fixture = Fixture::new();
        let bound = fixture.trait_bound_with("partial-eq", Fixture::boolean());
        let obligation = fixture.obligation(bound, Fixture::int());
        let events = fixture.discharge(vec![obligation], ObligationPass::Final);
        assert_eq!(Fixture::kinds(&events), ["missing trait"]);
    }

    #[test]
    fn the_bound_argument_is_resolved_before_selection() {
        let mut fixture = Fixture::new();
        let argument = fixture.var();
        fixture.bind(&argument, Fixture::int());
        let bound = fixture.trait_bound_with("partial-eq", argument);
        let obligation = fixture.obligation(bound, Fixture::int());
        let events = fixture.discharge(vec![obligation], ObligationPass::Final);
        assert_eq!(Fixture::structural_argument(&events), Some(Fixture::int()));
    }

    #[test]
    fn an_undecided_obligation_waits_in_the_deferring_pass() {
        let mut fixture = Fixture::new();
        let element = fixture.var();
        let open = fixture.vec_of(element);
        let obligation = fixture.obligation(fixture.trait_bound("display"), open);
        let events = fixture.discharge(vec![obligation], ObligationPass::Deferring);
        assert!(events.is_empty());
        assert_eq!(fixture.deferred_count(), 1);
    }
}
