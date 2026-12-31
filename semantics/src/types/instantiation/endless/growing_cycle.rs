use crate::source::Span;
use crate::types::instantiation::{InstantiationPath, InstantiationStep, TypeShape};
use crate::types::ty::Type;

pub(in crate::types::instantiation) struct GrowingCycle<'s> {
    growing: &'s InstantiationStep,
    returning: &'s InstantiationStep,
    rounds: [&'s InstantiationStep; 2],
}

impl<'s> GrowingCycle<'s> {
    pub(in crate::types::instantiation) fn of(path: &InstantiationPath<'s>) -> Option<Self> {
        let cycle = Self::last_cycle(path)?;
        let calls = &cycle[1..];
        let largest = Self::largest_growth(cycle);
        let growing = calls[largest];
        Some(Self {
            growing,
            returning: calls[(largest + 1) % calls.len()],
            rounds: Self::first_rounds(path.steps(), growing)?,
        })
    }

    fn largest_growth(cycle: &[&InstantiationStep]) -> usize {
        let growths = cycle.windows(2).map(|pair| Self::growth(pair[0], pair[1]));
        let largest = growths.enumerate().max_by_key(|(_, growth)| *growth);
        largest.expect("a cycle holds a call").0
    }

    fn first_rounds(
        steps: &[&'s InstantiationStep],
        growing: &InstantiationStep,
    ) -> Option<[&'s InstantiationStep; 2]> {
        let steps = steps.iter().copied();
        let same_definition: Vec<&InstantiationStep> = steps
            .filter(|step| step.instance.definition() == growing.instance.definition())
            .collect();
        let same_call = same_definition.iter().copied();
        let same_call: Vec<&InstantiationStep> =
            same_call.filter(|step| step.site == growing.site).collect();
        Self::first_growth(&same_call).or_else(|| Self::first_growth(&same_definition))
    }

    fn first_growth(rounds: &[&'s InstantiationStep]) -> Option<[&'s InstantiationStep; 2]> {
        let first = rounds[0];
        let mut later = rounds.iter().copied();
        let larger = later.find(|round| round.instance.size() > first.instance.size())?;
        Some([first, larger])
    }

    pub(in crate::types::instantiation) fn growing_site(&self) -> Span {
        self.growing.site
    }

    pub(in crate::types::instantiation) fn returning_site(&self) -> Option<Span> {
        let site = self.returning.site;
        (site != self.growing.site).then_some(site)
    }

    pub(in crate::types::instantiation) fn rounds(&self) -> [&'s InstantiationStep; 2] {
        self.rounds
    }

    pub(in crate::types::instantiation) fn grown_argument(&self) -> usize {
        self.argument_pairs()
            .position(|(earlier, later)| {
                TypeShape::of(later).size() > TypeShape::of(earlier).size()
            })
            .expect("a larger round has a larger argument")
    }

    pub(in crate::types::instantiation) fn grows_by_references(&self) -> bool {
        self.argument_pairs().any(|(earlier, later)| {
            let (earlier, later) = (TypeShape::of(earlier), TypeShape::of(later));
            let added = later
                .reference_count()
                .saturating_sub(earlier.reference_count());
            added > 0 && earlier.size() + added == later.size()
        })
    }

    fn argument_pairs(&self) -> impl Iterator<Item = (&'s Type, &'s Type)> {
        let [earlier, later] = self.rounds;
        let earlier = earlier.instance.arguments().iter();
        earlier.zip(later.instance.arguments())
    }

    fn last_cycle<'p>(path: &'p InstantiationPath<'s>) -> Option<&'p [&'s InstantiationStep]> {
        let (steps, last) = (path.steps(), path.last());
        let start = steps.iter().rposition(|step| {
            step.instance.definition() == last.instance.definition()
                && step.instance.size() < last.instance.size()
        })?;
        Some(&steps[start..])
    }

    fn growth(caller: &InstantiationStep, called: &InstantiationStep) -> usize {
        let called_size = called.instance.size();
        called_size.saturating_sub(caller.instance.size())
    }
}

#[cfg(test)]
mod tests {
    use super::GrowingCycle;
    use crate::core::BindingId;
    use crate::source::{SourceId, Span};
    use crate::types::instantiation::{Instance, InstantiationPath, InstantiationStep};
    use crate::types::ty::Type;

    struct StepsFixture;

    impl StepsFixture {
        const DEFINITION: BindingId = BindingId::from_index(0);

        fn nested_by(depths: &[usize]) -> Vec<InstantiationStep> {
            let depths = depths.iter().enumerate();
            depths
                .map(|(position, depth)| InstantiationStep {
                    instance: Instance::of_method(Self::DEFINITION, &[Self::reference(*depth)]),
                    site: Self::site(position),
                    caller: position.checked_sub(1),
                })
                .collect()
        }

        fn at_one_call(depths: &[usize]) -> Vec<InstantiationStep> {
            let steps = Self::nested_by(depths).into_iter();
            steps
                .map(|step| InstantiationStep {
                    site: Self::site(0),
                    ..step
                })
                .collect()
        }

        fn beside_a_constant_argument(depths: &[usize]) -> Vec<InstantiationStep> {
            let steps = Self::nested_by(depths).into_iter().zip(depths);
            steps
                .map(|(step, depth)| InstantiationStep {
                    instance: Instance::of_method(
                        Self::DEFINITION,
                        &[Type::unit(), Self::reference(*depth)],
                    ),
                    ..step
                })
                .collect()
        }

        fn show_a_cycle(steps: &[InstantiationStep]) -> bool {
            GrowingCycle::of(&InstantiationPath::to(steps.len() - 1, steps)).is_some()
        }

        fn site(position: usize) -> Span {
            Span::new(SourceId::new(0), position..position)
        }

        fn reference(depth: usize) -> Type {
            (0..depth).fold(Type::unit(), |ty, _| Type::shared(ty))
        }
    }

    #[test]
    fn the_rounds_skip_a_call_whose_type_shrinks() {
        let steps = StepsFixture::nested_by(&[3, 1, 4]);
        let cycle = GrowingCycle::of(&InstantiationPath::to(2, &steps)).expect("the type grows");
        let rounds = cycle
            .rounds()
            .map(|round| round.instance.arguments()[0].clone());
        let expected = [3, 4].map(StepsFixture::reference);
        assert_eq!(rounds, expected);
    }

    #[test]
    fn the_growing_call_is_found_before_a_call_whose_type_shrinks() {
        let steps = StepsFixture::nested_by(&[1, 4, 3]);
        let cycle = GrowingCycle::of(&InstantiationPath::to(2, &steps)).expect("the type grows");
        assert_eq!(cycle.growing_site(), steps[1].site);
    }

    #[test]
    fn the_grown_argument_is_found_after_one_that_keeps_its_size() {
        let steps = StepsFixture::beside_a_constant_argument(&[1, 2]);
        let cycle = GrowingCycle::of(&InstantiationPath::to(1, &steps)).expect("the type grows");
        assert_eq!(cycle.grown_argument(), 1);
    }

    #[test]
    fn a_path_that_ends_at_its_smallest_type_has_no_growing_cycle() {
        assert!(!StepsFixture::show_a_cycle(&StepsFixture::nested_by(&[
            3, 4, 2
        ])));
    }

    #[test]
    fn growth_after_the_same_call_at_a_larger_type_has_no_rounds_to_show() {
        assert!(StepsFixture::show_a_cycle(&StepsFixture::at_one_call(&[
            1, 2, 3
        ])));
        assert!(!StepsFixture::show_a_cycle(&StepsFixture::at_one_call(&[
            9, 1, 2, 3
        ])));
    }
}
