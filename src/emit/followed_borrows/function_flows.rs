use super::chosen_flow::ChosenFlow;
use super::closure_flows::ClosureFlows;
use super::function_choices::{FunctionChoices, KnownFunction};
use crate::emit::held_locals::{HeldLocals, HeldValue};
use crate::emit::owner_rules::OwnerRules;
use crate::emit::store_targets::StoreTargets;
use crate::ownership::{
    CalledSignature, CarriedType, FollowedArgument, FunctionFlow, PassedFunctions, UnknownFunctions,
};
use crate::types::{TypedArgument, TypedExpr, TypedLambda};

#[derive(Clone, Copy)]
pub struct FunctionFlows<'r, 'p> {
    rules: &'r OwnerRules<'p>,
    closures: &'r dyn ClosureFlows,
    held: Option<&'r HeldLocals>,
}

impl<'r, 'p> FunctionFlows<'r, 'p> {
    pub fn new(rules: &'r OwnerRules<'p>, closures: &'r dyn ClosureFlows) -> Self {
        Self {
            rules,
            closures,
            held: None,
        }
    }

    pub fn beside<'h>(self, held: &'h HeldLocals) -> FunctionFlows<'h, 'p>
    where
        'r: 'h,
    {
        FunctionFlows {
            held: Some(held),
            ..self
        }
    }

    pub fn rules(self) -> &'r OwnerRules<'p> {
        self.rules
    }

    pub fn choices<'e>(self, function: &'e TypedExpr) -> Vec<KnownFunction<'e, 'p>> {
        FunctionChoices::new(self.rules.signatures()).of(function)
    }

    pub fn of(self, function: &TypedExpr, inputs: &[CarriedType]) -> Option<ChosenFlow> {
        (self.choices(function).into_iter())
            .map(|choice| self.through(choice, inputs))
            .try_fold(ChosenFlow::of_nothing(inputs.len()), |chosen, flow| {
                Some(chosen.merged(flow?))
            })
    }

    fn through(self, choice: KnownFunction<'_, 'p>, inputs: &[CarriedType]) -> Option<ChosenFlow> {
        match choice {
            KnownFunction::Signature(signature) => {
                Some(Self::through_signature(&signature, inputs))
            }
            KnownFunction::Closure(lambda) => Some(self.through_closure(lambda, inputs)),
            KnownFunction::Unseen(function) => {
                let receives_nothing = inputs.iter().all(CarriedType::is_free);
                (receives_nothing && self.is_apart_from_the_borrow(function))
                    .then(|| ChosenFlow::of_nothing(inputs.len()))
            }
        }
    }

    fn is_apart_from_the_borrow(self, function: &TypedExpr) -> bool {
        (self.held).is_some_and(|held| !held.is_empty() && !held.are_mentioned_in(function))
    }

    fn through_signature(signature: &CalledSignature<'_>, inputs: &[CarriedType]) -> ChosenFlow {
        let positions = 0..inputs.len();
        let of_input = |(position, carried): (usize, &CarriedType)| {
            let followed = FollowedArgument::new(signature, (position, carried), &UnknownFunctions);
            let written = |other: usize| {
                if other != position && followed.may_be_stored_in(other) {
                    CarriedType::Whole
                } else {
                    CarriedType::Free
                }
            };
            ChosenFlow {
                flow: FunctionFlow {
                    result: followed.result(),
                    parameters: positions.clone().map(written).collect(),
                },
                stores: StoreTargets::default(),
            }
        };
        (inputs.iter().enumerate())
            .filter(|(_, carried)| !carried.is_free())
            .map(of_input)
            .fold(ChosenFlow::of_nothing(inputs.len()), ChosenFlow::merged)
    }

    pub fn through_closure(self, lambda: &TypedLambda, inputs: &[CarriedType]) -> ChosenFlow {
        let parameters = (lambda.params.iter().zip(inputs)).map(|(parameter, carried)| {
            let local = parameter.binding;
            (local, HeldValue::everywhere(carried.clone()))
        });
        let mut held = self.held.cloned().unwrap_or_default();
        held.extend(parameters);
        self.closures.flow_of(lambda, held)
    }
}

pub struct ArgumentFunctions<'r, 'p> {
    flows: FunctionFlows<'r, 'p>,
    arguments: &'r [TypedArgument],
}

impl<'r, 'p> ArgumentFunctions<'r, 'p> {
    pub fn new(flows: FunctionFlows<'r, 'p>, arguments: &'r [TypedArgument]) -> Self {
        Self { flows, arguments }
    }
}

impl PassedFunctions for ArgumentFunctions<'_, '_> {
    fn flow_of(&self, position: usize, inputs: &[CarriedType]) -> Option<FunctionFlow> {
        let function = &self.arguments.get(position)?.value;
        Some(self.flows.of(function, inputs)?.flow)
    }
}
