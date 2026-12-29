use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::body_facts::BodyFacts;
use super::held_value::HeldValue;
use super::holdings::Holdings;
use super::lambda_bodies::LambdaBodies;
use super::lender::Lender;
use super::lending::Lending;
use crate::core::BindingId;
use crate::ownership::definitions::LocalDefinitions;
use crate::ownership::loan_slots::{FunctionLinks, Slot, SlotLinks};
use crate::types::TypedLambda;

pub struct ClosureFlow<'w> {
    lambda: &'w TypedLambda,
    values: Vec<HeldValue>,
    captured_places: Vec<(Slot, Lending)>,
}

impl<'w> ClosureFlow<'w> {
    pub fn of(lambda: &'w TypedLambda, bodies: &dyn LambdaBodies<'w>) -> Option<Self> {
        let values = bodies.rules().values();
        values.ties_through_functions()?;
        let slots = values.fields().parts().slots();
        if !slots.show_every_borrow(&lambda.body.tail()?.ty) {
            return None;
        }
        let facts = bodies.facts(lambda);
        let returned = facts.result_flows().values()?;
        if facts.result_flows().change_one_of(&returned) {
            return None;
        }
        let own = LocalDefinitions::default().of(lambda);
        Some(Self {
            lambda,
            values: Self::entering(returned, lambda, &own),
            captured_places: Self::captured_places(&facts, &own),
        })
    }

    fn entering(
        returned: Vec<HeldValue>,
        lambda: &TypedLambda,
        own: &FxHashSet<BindingId>,
    ) -> Vec<HeldValue> {
        let is_parameter = |binding| lambda.params.iter().any(|held| held.binding == binding);
        (returned.into_iter())
            .filter(|value| is_parameter(value.binding()) || !own.contains(&value.binding()))
            .collect()
    }

    fn captured_places(facts: &BodyFacts<'_>, own: &FxHashSet<BindingId>) -> Vec<(Slot, Lending)> {
        (facts.result_flows().lendings())
            .filter(|(_, lending)| !own.contains(&lending.lent().root()))
            .map(|(slot, lending)| (slot, lending.clone()))
            .collect()
    }

    pub fn links(&self) -> FunctionLinks {
        let parameters = self.lambda.params.iter();
        let links = parameters.map(|parameter| Rc::new(self.links_from(parameter.binding)));
        FunctionLinks::new(links.collect())
    }

    fn links_from(&self, parameter: BindingId) -> SlotLinks {
        (self.values.iter())
            .filter(|value| value.binding() == parameter)
            .map(HeldValue::placement)
            .collect()
    }

    pub fn captured(&self, lender: &mut Lender<'_>) -> Holdings {
        let is_captured = |value: &&HeldValue| {
            (self.lambda.params.iter()).all(|held| held.binding != value.binding())
        };
        let values = (self.values.iter().filter(is_captured)).map(|value| Holdings::from(*value));
        let places = (self.captured_places.iter()).map(|place| lender.record(place.clone()));
        values
            .chain(places)
            .fold(Holdings::default(), Holdings::merged)
    }
}

#[cfg(test)]
mod tests {
    use super::ClosureFlow;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loan_slots::{Slot, SlotStep};
    use crate::ownership::loans::body_walk::BodyWalk;
    use crate::ownership::loans::loan_rules::LoanRules;
    use crate::ownership::loans::loan_source::LoanSource;
    use crate::types::TypedProgram;

    struct FlowFixture;

    impl FlowFixture {
        fn half(index: usize) -> Slot {
            Slot::TOP.step(SlotStep::Argument(index))
        }

        fn slots_given(half: usize, body: &str) -> Option<Vec<Slot>> {
            Self::slots_given_under(LoanSource::rules, (half, body))
        }

        fn slots_given_under(
            rules: impl Fn(&TypedProgram) -> LoanRules<'_>,
            (half, body): (usize, &str),
        ) -> Option<Vec<Slot>> {
            let source = LambdaSource::new(&format!(
                "(defn main ()\n  (local f (fn ((p (pair (ref str) (ref str)))) {body}))\n  (f (pair \"a\" \"b\")))"
            ));
            let program = source.program();
            let rules = rules(program);
            let flow = ClosureFlow::of(source.lambda("f"), &BodyWalk::new(&rules))?;
            let links = flow.links().of_parameter(0);
            Some(links.carry(Self::half(half)).collect())
        }
    }

    #[test]
    fn a_closure_that_swaps_the_halves_gives_each_in_the_place_of_the_other() {
        let swapped = "(pair (second p) (first p))";
        assert_eq!(
            FlowFixture::slots_given(0, swapped),
            Some(vec![FlowFixture::half(1)])
        );
    }

    #[test]
    fn a_closure_does_not_show_its_halves_to_a_walk_that_keeps_values_whole() {
        let halves = FlowFixture::slots_given_under(LoanSource::whole_rules, (0, "p"));
        assert_eq!(halves, None);
    }

    #[test]
    fn a_closure_that_returns_a_closure_does_not_show_its_halves() {
        assert_eq!(FlowFixture::slots_given(0, "(fn () (first p))"), None);
    }

    #[test]
    fn a_closure_that_changes_what_it_returns_does_not_show_its_halves() {
        let changed =
            "(local t (pair (first p) (first p))) (set! t (pair (second p) (second p))) t";
        assert_eq!(FlowFixture::slots_given(1, changed), None);
    }

    #[test]
    fn a_closure_that_changes_another_value_shows_its_halves() {
        let kept = "(local n 0) (set! n (+ n 1)) (println n) p";
        assert_eq!(
            FlowFixture::slots_given(0, kept),
            Some(vec![FlowFixture::half(0)])
        );
    }

    #[test]
    fn a_closure_that_returns_a_literal_gives_no_half() {
        assert_eq!(FlowFixture::slots_given(0, "\"literal\""), Some(vec![]));
    }

    #[test]
    fn a_closure_past_the_most_values_does_not_show_its_halves() {
        let locals: String = (1..70)
            .map(|index| format!("(local t{index} t{}) ", index - 1))
            .collect();
        let chained = format!("(local t0 p) {locals} t69");
        assert_eq!(FlowFixture::slots_given(0, &chained), None);
    }
}
