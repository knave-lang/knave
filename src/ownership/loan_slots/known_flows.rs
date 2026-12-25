use super::function_flows::FunctionFlow;
use super::function_links::{FunctionLinks, PassedFunctions};
use super::slot::Slot;
use super::slot_links::SlotLinks;
use super::slot_move::SlotMove;
use super::slot_origin::{SlotOrigin, TypeSlot};
use super::slot_path::SlotPath;
use super::type_slots::TypeSlots;
use crate::types::{Lifetime, Type};

type Reached<'t> = (SlotOrigin<'t>, SlotMove);

struct Turn<'t> {
    taken: SlotOrigin<'t>,
    given: Reached<'t>,
}

pub struct KnownFlows<'t> {
    turns: Vec<Turn<'t>>,
    given_to_hidden_calls: Vec<SlotOrigin<'t>>,
}

impl<'t> KnownFlows<'t> {
    const MOST_REACHED: usize = 64;

    pub fn of(parameters: &[&'t Type], passed: &PassedFunctions, slots: TypeSlots<'_>) -> Self {
        let turns = (parameters.iter().enumerate())
            .flat_map(
                |(position, parameter)| match (passed.at(position), parameter) {
                    (Some(links), Type::Function(_, taken, given)) => {
                        Self::turns_of_known((taken, given), links, slots)
                    }
                    _ => Self::turns_of_unknown(parameter, slots),
                },
            )
            .collect();
        Self {
            turns,
            given_to_hidden_calls: slots.given_to_hidden_calls(parameters),
        }
    }

    fn turns_of_known(
        (parameters, result): (&'t [Type], &'t Type),
        links: &FunctionLinks,
        slots: TypeSlots<'_>,
    ) -> Vec<Turn<'t>> {
        let given = slots.of(result);
        let mut turns = Vec::new();
        for (position, parameter) in parameters.iter().enumerate() {
            let inside = links.of_parameter(position);
            for taken in slots.of(parameter) {
                let entered = SlotLinks::from(Self::entering(&taken)).then(&inside);
                turns.extend(given.iter().flat_map(|given| {
                    let left = entered.then(&Self::leaving(given).into());
                    left.moves()
                        .map(|link| Turn {
                            taken: taken.origin,
                            given: (given.origin, link),
                        })
                        .collect::<Vec<_>>()
                }));
            }
        }
        turns
    }

    fn turns_of_unknown(parameter: &'t Type, slots: TypeSlots<'_>) -> Vec<Turn<'t>> {
        (slots.of(parameter).into_iter())
            .filter(|slot| matches!(slot.origin, SlotOrigin::Function(_)))
            .flat_map(|slot| Self::every_turn(slot.origin, &FunctionFlow::of(slot.origin, slots)))
            .collect()
    }

    fn every_turn(function: SlotOrigin<'t>, flow: &FunctionFlow<'t>) -> Vec<Turn<'t>> {
        (flow.taken().iter().chain([&function]))
            .flat_map(|taken| flow.given().iter().map(move |given| (*taken, *given)))
            .map(|(taken, given)| Turn {
                taken,
                given: (given, SlotMove::ANYWHERE),
            })
            .collect()
    }

    pub fn links(&self, source: &TypeSlot<'t>, target: &TypeSlot<'t>) -> SlotLinks {
        let region = Slot::beneath(source.slot.path());
        let start = vec![(source.origin, Self::leaving(source))];
        self.turned_into(target, (region, start))
    }

    pub fn links_from_a_result(&self, given: &[TypeSlot<'t>], target: &TypeSlot<'t>) -> SlotLinks {
        let start: Vec<Reached<'t>> = (given.iter())
            .filter(|slot| slot.origin != SlotOrigin::Lifetime(Lifetime::Elided))
            .map(|slot| (slot.origin, Self::leaving(slot)))
            .collect();
        let kept = Self::arriving_at(target, &start);
        kept.merged(self.turned_into(target, (Slot::ANYWHERE, start)))
    }

    fn turned_into(
        &self,
        target: &TypeSlot<'t>,
        (region, start): (Slot, Vec<Reached<'t>>),
    ) -> SlotLinks {
        let given = start.len();
        let reached = self.reached_from(start, region);
        if (reached.iter()).any(|(origin, _)| self.given_to_hidden_calls.contains(origin)) {
            return SlotMove::scattered(region, target.slot.path()).into();
        }
        Self::arriving_at(target, &reached[given..])
    }

    fn reached_from(&self, mut reached: Vec<Reached<'t>>, region: Slot) -> Vec<Reached<'t>> {
        let mut next = 0;
        while let Some((origin, link)) = reached.get(next).copied() {
            next += 1;
            for turn in self.turns.iter().filter(|turn| turn.taken == origin) {
                let (given, turned) = turn.given;
                let link = link.then(turned).map(|link| match reached.len() {
                    ..Self::MOST_REACHED => link,
                    _ => SlotMove::scattered(region, SlotPath::TOP),
                });
                let found = link.map(|link| (given, link));
                reached.extend(found.filter(|found| !reached.contains(found)));
            }
        }
        reached
    }

    fn arriving_at(target: &TypeSlot<'t>, reached: &[Reached<'t>]) -> SlotLinks {
        (reached.iter())
            .filter(|(origin, _)| *origin == target.origin)
            .filter_map(|(_, link)| link.then(Self::entering(target)))
            .collect()
    }

    fn leaving(slot: &TypeSlot) -> SlotMove {
        match slot.origin {
            SlotOrigin::Lifetime(_) => SlotMove::onto(slot.slot, SlotPath::TOP),
            _ if slot.slot.is_exact() => SlotMove::subtree(slot.slot.path(), SlotPath::TOP),
            _ => SlotMove::scattered(slot.slot, SlotPath::TOP),
        }
    }

    fn entering(slot: &TypeSlot) -> SlotMove {
        match slot.origin {
            _ if !slot.slot.is_exact() => SlotMove::scattered(Slot::ANYWHERE, slot.slot.path()),
            SlotOrigin::Lifetime(_) => SlotMove::onto(Slot::TOP, slot.slot.path()),
            _ => SlotMove::subtree(SlotPath::TOP, slot.slot.path()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use crate::core::BindingId;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loan_slots::type_slots::TypeSlots;
    use crate::ownership::loan_slots::{
        ElidedLifetimes, FunctionLinks, PassedFunctions, Signature, SignatureLinks, Slot,
        SlotLinks, SlotMove, SlotStep,
    };
    use crate::types::{ClosureKind, GenericId, Type};

    struct FlowFixture {
        parameters: Vec<Type>,
        result: Type,
        passed: PassedFunctions,
    }

    impl FlowFixture {
        fn generic(index: usize) -> Type {
            Type::Generic(GenericId::new(index))
        }

        fn function(taken: Type, given: Type) -> Type {
            Type::Function(ClosureKind::Fn, vec![taken], Box::new(given))
        }

        fn known(links: SlotLinks) -> Option<FunctionLinks> {
            Some(FunctionLinks::new(vec![Rc::new(links)]))
        }

        fn slot(steps: &[usize]) -> Slot {
            (steps.iter()).fold(Slot::TOP, |slot, step| slot.step(SlotStep::Argument(*step)))
        }

        fn carried(&self, steps: &[usize]) -> Vec<Slot> {
            let source = LambdaSource::new("(defn main ())");
            let signature = Signature {
                parameters: self.parameters.iter().collect(),
                result: &self.result,
                elided: ElidedLifetimes::MatchByDepth,
            };
            SignatureLinks::new(&signature, TypeSlots::new(source.program()))
                .through(&self.passed)
                .parameter_links(0)
                .carry(Self::slot(steps))
                .collect()
        }
    }

    #[test]
    fn a_known_function_sends_each_half_where_its_links_do() {
        let [first, second] = [0, 1].map(|half| FlowFixture::slot(&[half]).path());
        let swapped = SlotLinks::from_iter([
            SlotMove::subtree(first, second),
            SlotMove::subtree(second, first),
        ]);
        let [taken, given] = [0, 1].map(FlowFixture::generic);
        let mapped = FlowFixture {
            parameters: vec![taken.clone(), FlowFixture::function(taken, given.clone())],
            result: given,
            passed: PassedFunctions::new(vec![None, FlowFixture::known(swapped)]),
        };
        assert_eq!(mapped.carried(&[0]), [FlowFixture::slot(&[1])]);
        assert_eq!(mapped.carried(&[1]), [FlowFixture::slot(&[0])]);
    }

    #[test]
    fn a_known_function_that_keeps_nothing_links_nothing() {
        let [taken, given] = [0, 1].map(FlowFixture::generic);
        let dropped = FlowFixture {
            parameters: vec![taken.clone(), FlowFixture::function(taken, given.clone())],
            result: given,
            passed: PassedFunctions::new(vec![None, FlowFixture::known(SlotLinks::default())]),
        };
        assert_eq!(dropped.carried(&[0]), []);
    }

    #[test]
    fn an_unknown_function_after_a_known_one_links_every_part() {
        let [taken, turned, given] = [0, 1, 2].map(FlowFixture::generic);
        let chained = FlowFixture {
            parameters: vec![
                taken.clone(),
                FlowFixture::function(taken, turned.clone()),
                FlowFixture::function(turned, given.clone()),
            ],
            result: given,
            passed: PassedFunctions::new(vec![
                None,
                FlowFixture::known(SlotMove::STAY.into()),
                None,
            ]),
        };
        assert_eq!(chained.carried(&[0]), [Slot::ANYWHERE]);
    }

    #[test]
    fn a_function_that_opens_its_own_result_without_end_settles_on_every_part() {
        let held = FlowFixture::generic(0);
        let halves = Type::Named(BindingId::from_index(0), vec![held.clone(), held.clone()]);
        let opened = FlowFixture {
            parameters: vec![held.clone(), FlowFixture::function(held.clone(), halves)],
            result: held,
            passed: PassedFunctions::new(vec![None, FlowFixture::known(SlotMove::STAY.into())]),
        };
        let deep = [0, 1].repeat(4);
        assert!(opened.carried(&deep).contains(&Slot::ANYWHERE));
    }

    #[test]
    fn a_closure_beside_a_known_one_gives_what_it_captures() {
        let [turned, given] = [0, 1].map(FlowFixture::generic);
        let beside = FlowFixture {
            parameters: vec![
                FlowFixture::function(turned.clone(), given.clone()),
                FlowFixture::function(turned.clone(), turned),
            ],
            result: given,
            passed: PassedFunctions::new(vec![None, FlowFixture::known(SlotMove::STAY.into())]),
        };
        assert!(beside.carried(&[]).contains(&Slot::ANYWHERE));
    }

    #[test]
    fn a_part_past_the_last_index_goes_through_a_known_function_whole() {
        let [taken, given] = [0, 1].map(FlowFixture::generic);
        let past = |held: &Type| Type::Named(BindingId::from_index(0), vec![held.clone(); 16]);
        let through = |source: Type, result: Type| FlowFixture {
            parameters: vec![source, FlowFixture::function(taken.clone(), given.clone())],
            result,
            passed: PassedFunctions::new(vec![None, FlowFixture::known(SlotMove::STAY.into())]),
        };
        let taken_past = through(past(&taken), given.clone());
        assert!(taken_past.carried(&[15, 1]).contains(&Slot::ANYWHERE));
        let given_past = through(taken.clone(), past(&given));
        assert!(given_past.carried(&[1]).contains(&Slot::ANYWHERE));
    }
}
