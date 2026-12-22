use super::{InstantiationPath, InstantiationStep, TypeShape};
use crate::source::Span;
use crate::types::ty::Type;

pub(super) struct GrowingCycle<'s> {
    growing: &'s InstantiationStep,
    returning: &'s InstantiationStep,
    rounds: [&'s InstantiationStep; 2],
}

impl<'s> GrowingCycle<'s> {
    pub(super) fn of(path: &InstantiationPath<'s>) -> Option<Self> {
        let steps = path.steps();
        let cycle = Self::last_cycle(steps)?;
        let growths = cycle.windows(2).map(|pair| Self::growth(pair[0], pair[1]));
        let largest = growths.enumerate().max_by_key(|(_, growth)| *growth)?.0;
        let calls = &cycle[1..];
        let growing = calls[largest];
        Some(Self {
            growing,
            returning: calls[(largest + 1) % calls.len()],
            rounds: Self::first_rounds(steps, growing)?,
        })
    }

    fn first_rounds(
        steps: &[&'s InstantiationStep],
        growing: &InstantiationStep,
    ) -> Option<[&'s InstantiationStep; 2]> {
        let same_definition = steps
            .iter()
            .copied()
            .filter(|step| step.instance.definition() == growing.instance.definition());
        let same_call = same_definition
            .clone()
            .filter(|step| step.site == growing.site);
        Self::first_growth(same_call).or_else(|| Self::first_growth(same_definition))
    }

    fn first_growth(
        mut rounds: impl Iterator<Item = &'s InstantiationStep>,
    ) -> Option<[&'s InstantiationStep; 2]> {
        let first = rounds.next()?;
        let larger = rounds.find(|round| round.instance.size() > first.instance.size())?;
        Some([first, larger])
    }

    pub(super) fn growing_site(&self) -> Span {
        self.growing.site
    }

    pub(super) fn returning_site(&self) -> Option<Span> {
        let site = self.returning.site;
        (site != self.growing.site).then_some(site)
    }

    pub(super) fn rounds(&self) -> [&'s InstantiationStep; 2] {
        self.rounds
    }

    pub(super) fn grown_argument(&self) -> Option<usize> {
        self.argument_pairs().position(|(earlier, later)| {
            TypeShape::of(later).size() > TypeShape::of(earlier).size()
        })
    }

    pub(super) fn grows_by_references(&self) -> bool {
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

    fn last_cycle<'p>(steps: &'p [&'s InstantiationStep]) -> Option<&'p [&'s InstantiationStep]> {
        let (last, earlier) = steps.split_last()?;
        let start = earlier.iter().rposition(|step| {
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
    use crate::types::endless_instantiation::{Instance, InstantiationPath, InstantiationStep};
    use crate::types::ty::Type;

    struct StepsFixture;

    impl StepsFixture {
        const DEFINITION: BindingId = BindingId::from_index(0);

        fn nested_by(depths: &[usize]) -> Vec<InstantiationStep> {
            let depths = depths.iter().enumerate();
            depths
                .map(|(position, depth)| InstantiationStep {
                    instance: Instance::of_method(Self::DEFINITION, &[Self::reference(*depth)]),
                    site: Span::new(SourceId::new(0), position..position),
                    caller: position.checked_sub(1),
                })
                .collect()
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
}
