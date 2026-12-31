use crate::types::instantiation::{InstantiationPath, InstantiationStep, TypeShape};

pub(in crate::types::instantiation) struct RepeatedGrowth<'p, 's> {
    steps: &'p [&'s InstantiationStep],
}

impl<'p, 's> RepeatedGrowth<'p, 's> {
    const ROUNDS: usize = 3;

    pub(in crate::types::instantiation) fn of(path: &'p InstantiationPath<'s>) -> Self {
        Self {
            steps: path.steps(),
        }
    }

    pub(in crate::types::instantiation) fn is_shown(&self) -> bool {
        let mut lengths = 1..=self.steps.len() / Self::ROUNDS;
        lengths.any(|length| {
            let mut spans = self.steps.windows(length * Self::ROUNDS);
            spans.any(|rounds| Self::repeats_and_grows(rounds, length))
        })
    }

    fn repeats_and_grows(rounds: &[&InstantiationStep], length: usize) -> bool {
        let repeated = || rounds.iter().zip(&rounds[length..]);
        repeated().all(|(earlier, later)| Self::is_same_call(earlier, later))
            && repeated().all(|(earlier, later)| Self::keeps_every_part(earlier, later))
            && repeated().any(|(earlier, later)| earlier.instance.size() < later.instance.size())
    }

    fn is_same_call(earlier: &InstantiationStep, later: &InstantiationStep) -> bool {
        earlier.site == later.site && earlier.instance.definition() == later.instance.definition()
    }

    fn keeps_every_part(earlier: &InstantiationStep, later: &InstantiationStep) -> bool {
        let arguments = earlier.instance.arguments().iter();
        let mut pairs = arguments.zip(later.instance.arguments());
        pairs.all(|(earlier, later)| {
            let kept = TypeShape::of(later).constructor_counts();
            let mut needed = TypeShape::of(earlier).constructor_counts().into_iter();
            needed.all(|(constructor, count)| {
                kept.get(&constructor).is_some_and(|kept| *kept >= count)
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::RepeatedGrowth;
    use crate::core::BindingId;
    use crate::source::{SourceId, Span};
    use crate::types::instantiation::{Instance, InstantiationPath, InstantiationStep};
    use crate::types::ty::Type;

    struct RoundsFixture {
        steps: Vec<InstantiationStep>,
    }

    impl RoundsFixture {
        fn of(calls: &[(usize, &[usize])]) -> Self {
            let calls = calls.iter().enumerate();
            let steps = calls.map(|(position, (site, depths))| {
                let arguments: Vec<Type> =
                    depths.iter().map(|depth| Self::reference(*depth)).collect();
                InstantiationStep {
                    instance: Instance::of_method(BindingId::from_index(0), &arguments),
                    site: Span::new(SourceId::new(0), *site..*site),
                    caller: position.checked_sub(1),
                }
            });
            Self {
                steps: steps.collect(),
            }
        }

        fn reference(depth: usize) -> Type {
            (0..depth).fold(Type::unit(), |ty, _| Type::shared(ty))
        }

        fn show_growth(&self) -> bool {
            let path = InstantiationPath::to(self.steps.len() - 1, &self.steps);
            RepeatedGrowth::of(&path).is_shown()
        }
    }

    #[test]
    fn a_call_that_grows_the_type_in_each_round_shows_growth() {
        assert!(RoundsFixture::of(&[(0, &[1]), (0, &[2]), (0, &[3])]).show_growth());
    }

    #[test]
    fn a_cycle_of_two_calls_shows_growth_after_an_unrelated_start() {
        let calls: [(usize, &[usize]); 7] = [
            (5, &[9]),
            (0, &[1]),
            (1, &[2]),
            (0, &[2]),
            (1, &[3]),
            (0, &[3]),
            (1, &[4]),
        ];
        assert!(RoundsFixture::of(&calls).show_growth());
    }

    #[test]
    fn a_side_call_after_the_rounds_keeps_the_growth_shown() {
        let calls: [(usize, &[usize]); 7] = [
            (0, &[1]),
            (1, &[2]),
            (0, &[2]),
            (1, &[3]),
            (0, &[3]),
            (1, &[4]),
            (2, &[4]),
        ];
        assert!(RoundsFixture::of(&calls).show_growth());
    }

    #[test]
    fn two_rounds_do_not_show_growth() {
        assert!(!RoundsFixture::of(&[(0, &[1]), (0, &[2])]).show_growth());
    }

    #[test]
    fn different_calls_do_not_show_growth() {
        assert!(!RoundsFixture::of(&[(0, &[1]), (1, &[2]), (2, &[3])]).show_growth());
    }

    #[test]
    fn rounds_of_one_size_do_not_show_growth() {
        assert!(!RoundsFixture::of(&[(0, &[2]), (0, &[2]), (0, &[2])]).show_growth());
    }

    #[test]
    fn an_argument_that_shrinks_beside_one_that_grows_does_not_show_growth() {
        let calls: [(usize, &[usize]); 3] = [(0, &[3, 1]), (0, &[2, 5]), (0, &[1, 9])];
        assert!(!RoundsFixture::of(&calls).show_growth());
    }
}
