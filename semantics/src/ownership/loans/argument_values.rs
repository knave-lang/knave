use super::body_builder::BodyBuilder;
use super::expression_walk::ExpressionWalk;
use super::fitted_passing::FittedPassing;
use super::passed_holdings::PassedHoldings;
use super::place_holdings::PlaceHoldings;
use super::place_walk::{PlaceWalk, WalkedPlace};
use super::point_id::PointId;
use super::waiting::CallWait;
use super::waiting::{ArgumentValue, EvaluatedArgument};
use crate::types::TypedExpr;

pub struct ArgumentValues<'w> {
    passings: Vec<FittedPassing<'w>>,
}

pub struct EvaluatedArguments {
    pub end: PointId,
    pub arguments: Vec<EvaluatedArgument>,
}

impl<'w> ArgumentValues<'w> {
    pub fn new(passings: Vec<FittedPassing<'w>>) -> Self {
        Self { passings }
    }

    pub fn evaluate(&self, walk: &mut dyn ExpressionWalk<'w>, at: PointId) -> EvaluatedArguments {
        let mut evaluated = EvaluatedArguments {
            end: at,
            arguments: Vec::with_capacity(self.passings.len()),
        };
        for passing in &self.passings {
            let argument = Self::evaluate_one(passing, walk, evaluated.end);
            evaluated.end = argument.evaluated_at;
            evaluated.arguments.push(argument);
        }
        evaluated
    }

    fn evaluate_one(
        passing: &FittedPassing<'w>,
        walk: &mut dyn ExpressionWalk<'w>,
        at: PointId,
    ) -> EvaluatedArgument {
        let value = passing.evaluated_value();
        if passing.lends_its_results_as_mut() {
            walk.lend_results_of(value);
        }
        let walked = if passing.takes_the_place() {
            PlaceWalk::new(walk).walk(value, at)
        } else {
            Self::read(value, walk, at)
        };
        let value = if passing.waits_for_the_call() {
            ArgumentValue::Waiting(walked.held)
        } else {
            let mut lender = walk.builder().lender(walked.end);
            ArgumentValue::Passed(passing.pass(walked.held, &mut lender))
        };
        EvaluatedArgument {
            evaluated_at: walked.end,
            value,
        }
    }

    fn read(value: &'w TypedExpr, walk: &mut dyn ExpressionWalk<'w>, at: PointId) -> WalkedPlace {
        let read = walk.expr(value, at);
        WalkedPlace {
            end: read.end,
            held: PlaceHoldings::from(read.held),
        }
    }

    pub fn pass(
        &self,
        evaluated: Vec<EvaluatedArgument>,
        builder: &mut BodyBuilder<'w>,
        called_at: PointId,
    ) -> Vec<PassedHoldings> {
        let mut lender = builder.lender(called_at);
        (self.passings.iter().zip(evaluated))
            .map(|(passing, evaluated)| {
                let passed = match evaluated.value {
                    ArgumentValue::Passed(passed) => passed,
                    ArgumentValue::Waiting(held) => passing.pass(held, &mut lender),
                };
                let span = passing.argument().value.span;
                let wait = CallWait {
                    evaluated_at: evaluated.evaluated_at,
                    called_at,
                };
                lender.receive(&passed.received(), wait, span);
                passed
            })
            .collect()
    }
}
