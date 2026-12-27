use rustc_hash::FxHashSet;

use super::obligation::Obligation;
use super::obligation_pass::ObligationPass;
use super::obligation_queue::ObligationQueue;
use super::waiting_obligation::{OpenVariable, WaitingObligation};
use crate::types::bound_links::BoundLinks;
use crate::types::ty::TypeVar;
use crate::types::type_variables::TypeVariables;
use crate::types::unifier::Unifier;

pub(in crate::types) struct DueObligations<'u> {
    unifier: &'u mut Unifier,
}

impl<'u> DueObligations<'u> {
    pub(in crate::types) fn new(unifier: &'u mut Unifier) -> Self {
        Self { unifier }
    }

    pub(in crate::types) fn take(self, pass: ObligationPass) -> Vec<Obligation> {
        let mut queue = std::mem::take(self.unifier.obligations());
        let is_due = |waiting: &mut WaitingObligation| match pass {
            ObligationPass::Deferring => self.has_changed(waiting),
            ObligationPass::Final => true,
        };
        let mut due: Vec<Obligation> = (queue.of_checked_components())
            .extract_if(.., is_due)
            .map(|waiting| waiting.obligation)
            .collect();
        due.extend(queue.take());
        self.restore(queue);
        due
    }

    pub(in crate::types) fn take_linked(self, open: FxHashSet<TypeVar>) -> Vec<Obligation> {
        let mut queue = std::mem::take(self.unifier.obligations());
        let mut undecided = queue.take();
        let linked = self.linked_variables(&undecided, open);
        let is_linked = |obligation: &mut Obligation| {
            (self.free_variables(obligation).iter()).any(|var| linked.contains(var))
        };
        let due: Vec<Obligation> = undecided.extract_if(.., is_linked).collect();
        for obligation in undecided {
            queue.leave_undecided(obligation);
        }
        self.restore(queue);
        due
    }

    fn linked_variables(
        &self,
        undecided: &[Obligation],
        open: FxHashSet<TypeVar>,
    ) -> FxHashSet<TypeVar> {
        let mut links = BoundLinks::of(self.unifier);
        for obligation in undecided {
            links.tie(&self.free_variables(obligation).into_iter().collect());
        }
        links.reached_from(open.into_iter().collect())
    }

    pub(in crate::types) fn set_aside(self) {
        let mut queue = std::mem::take(self.unifier.obligations());
        let left = queue.take().into_iter();
        let waiting = left.map(|obligation| WaitingObligation {
            open: self.open_variables(&obligation),
            obligation,
        });
        queue.of_checked_components().extend(waiting);
        self.restore(queue);
    }

    fn restore(self, queue: ObligationQueue) {
        *self.unifier.obligations() = queue;
    }

    fn has_changed(&self, waiting: &WaitingObligation) -> bool {
        self.open_variables(&waiting.obligation) != waiting.open
    }

    fn open_variables(&self, obligation: &Obligation) -> Vec<OpenVariable> {
        (self.free_variables(obligation).into_iter())
            .map(|var| OpenVariable {
                var,
                literal: self.unifier.literal_kind(var),
            })
            .collect()
    }

    fn free_variables(&self, obligation: &Obligation) -> Vec<TypeVar> {
        let types = (obligation.bound.argument.iter()).chain([&obligation.implementor]);
        TypeVariables::new(self.unifier)
            .free_in_order(types)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::DueObligations;
    use crate::core::BindingId;
    use crate::types::macros::MacroCallSites;
    use crate::types::obligations::{Obligation, ObligationPass, ObligationSite};
    use crate::types::ty::{Bound, Type};
    use crate::types::type_variables::TypeVariables;
    use crate::types::unifier::{LiteralKind, Unifier};

    struct ComponentFixture {
        unifier: Unifier,
    }

    impl ComponentFixture {
        const OF_EARLIER_COMPONENT: BindingId = BindingId::from_index(0);
        const OF_THIS_COMPONENT: BindingId = BindingId::from_index(1);
        const REACHING: BindingId = BindingId::from_index(2);
        const APART: BindingId = BindingId::from_index(3);

        fn new() -> Self {
            Self {
                unifier: Unifier::default(),
            }
        }

        fn with_an_open_obligation_of_each_component() -> Self {
            let mut fixture = Self::new();
            let open = fixture.unifier.fresh();
            fixture.set_aside(&open, &Type::unit());
            fixture.defer(Self::OF_THIS_COMPONENT, &open, &Type::unit());
            fixture
        }

        fn set_aside(&mut self, argument: &Type, implementor: &Type) {
            self.defer(Self::OF_EARLIER_COMPONENT, argument, implementor);
            DueObligations::new(&mut self.unifier).set_aside();
        }

        fn defer(&mut self, required: BindingId, argument: &Type, implementor: &Type) {
            self.unifier.obligations().defer(Obligation {
                bound: Bound::with_argument(required, argument.clone()),
                implementor: implementor.clone(),
                site: ObligationSite {
                    span: MacroCallSites::span(0),
                },
            });
        }

        fn unify(&mut self, left: &Type, right: &Type) {
            let unified = (self.unifier).unify(left, right, MacroCallSites::span(0));
            assert!(unified.is_ok());
        }

        fn due(&mut self, pass: ObligationPass) -> Vec<BindingId> {
            Self::required(&DueObligations::new(&mut self.unifier).take(pass))
        }

        fn linked_to(&mut self, open: &Type) -> Vec<BindingId> {
            let open = TypeVariables::new(&self.unifier).free_in_each([open]);
            Self::required(&DueObligations::new(&mut self.unifier).take_linked(open))
        }

        fn required(obligations: &[Obligation]) -> Vec<BindingId> {
            (obligations.iter())
                .map(|obligation| obligation.bound.binding)
                .collect()
        }

        fn retries_the_set_aside(&mut self) -> bool {
            !self.due(ObligationPass::Deferring).is_empty()
        }
    }

    #[test]
    fn a_deferring_pass_retries_no_unchanged_obligation_of_an_earlier_component() {
        let mut fixture = ComponentFixture::with_an_open_obligation_of_each_component();
        assert_eq!(
            fixture.due(ObligationPass::Deferring),
            [ComponentFixture::OF_THIS_COMPONENT]
        );
    }

    #[test]
    fn the_final_pass_tries_the_obligations_of_every_component() {
        let mut fixture = ComponentFixture::with_an_open_obligation_of_each_component();
        assert_eq!(
            fixture.due(ObligationPass::Final),
            [
                ComponentFixture::OF_EARLIER_COMPONENT,
                ComponentFixture::OF_THIS_COMPONENT
            ]
        );
    }

    #[test]
    fn an_adoption_makes_an_obligation_of_an_earlier_component_worth_a_retry() {
        let mut fixture = ComponentFixture::with_an_open_obligation_of_each_component();
        fixture.due(ObligationPass::Deferring);
        assert!(!fixture.unifier.obligations().holds_untried());
        fixture.unifier.obligations().retry_undecided();
        assert!(fixture.unifier.obligations().holds_untried());
    }

    #[test]
    fn a_linked_pass_takes_the_obligations_that_reach_an_open_variable() {
        let mut fixture = ComponentFixture::new();
        let (open, between, apart) = (
            fixture.unifier.fresh(),
            fixture.unifier.fresh(),
            fixture.unifier.fresh(),
        );
        fixture.defer(ComponentFixture::REACHING, &between, &Type::unit());
        fixture.defer(ComponentFixture::REACHING, &open, &between);
        fixture.defer(ComponentFixture::APART, &apart, &Type::unit());
        let linked = fixture.linked_to(&open);
        assert_eq!(linked, [ComponentFixture::REACHING; 2]);
        assert!(!fixture.unifier.obligations().holds_untried());
        assert_eq!(
            fixture.due(ObligationPass::Deferring),
            [ComponentFixture::APART]
        );
    }

    #[test]
    fn an_obligation_waits_while_its_variables_stay_as_they_were() {
        let mut fixture = ComponentFixture::new();
        let (argument, unrelated) = (fixture.unifier.fresh(), fixture.unifier.fresh());
        fixture.set_aside(&argument, &Type::unit());
        fixture.unify(&unrelated, &Type::unit());
        assert!(!fixture.retries_the_set_aside());
    }

    #[test]
    fn an_obligation_whose_argument_took_a_type_is_retried() {
        let mut fixture = ComponentFixture::new();
        let argument = fixture.unifier.fresh();
        fixture.set_aside(&argument, &Type::unit());
        fixture.unify(&argument, &Type::unit());
        assert!(fixture.retries_the_set_aside());
    }

    #[test]
    fn an_obligation_whose_implementor_took_a_type_is_retried() {
        let mut fixture = ComponentFixture::new();
        let implementor = fixture.unifier.fresh();
        fixture.set_aside(&Type::unit(), &implementor);
        fixture.unify(&implementor, &Type::unit());
        assert!(fixture.retries_the_set_aside());
    }

    #[test]
    fn an_obligation_whose_variable_became_a_literal_is_retried() {
        let mut fixture = ComponentFixture::new();
        let argument = fixture.unifier.fresh();
        let literal = fixture.unifier.fresh_literal(LiteralKind::Integer);
        fixture.set_aside(&argument, &Type::unit());
        fixture.unify(&literal, &argument);
        assert_eq!(fixture.unifier.shallow(&argument), argument);
        assert!(fixture.retries_the_set_aside());
    }

    #[test]
    fn a_type_settled_before_the_component_closed_causes_no_retry() {
        let mut fixture = ComponentFixture::new();
        let argument = fixture.unifier.fresh();
        fixture.unify(&argument, &Type::unit());
        fixture.set_aside(&argument, &Type::unit());
        assert!(!fixture.retries_the_set_aside());
    }
}
