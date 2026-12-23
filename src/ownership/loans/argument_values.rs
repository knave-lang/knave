use super::argument_passing::{PassedArgument, Passing};
use super::expression_walk::ExpressionWalk;
use super::lender::Lender;
use super::passed_holdings::PassedHoldings;
use super::place_holdings::PlaceHoldings;
use super::place_walk::{PlaceWalk, WalkedPlace};
use super::point_id::PointId;
use crate::types::TypedArgument;

pub struct ArgumentValues<'w> {
    arguments: &'w [TypedArgument],
    passings: Vec<&'static dyn Passing>,
}

pub struct EvaluatedArguments {
    pub end: PointId,
    pub held: Vec<PlaceHoldings>,
}

impl<'w> ArgumentValues<'w> {
    pub fn new(arguments: &'w [TypedArgument], passings: Vec<&'static dyn Passing>) -> Self {
        Self {
            arguments,
            passings,
        }
    }

    pub fn evaluate(&self, walk: &mut dyn ExpressionWalk<'w>, at: PointId) -> EvaluatedArguments {
        let mut evaluated = EvaluatedArguments {
            end: at,
            held: Vec::with_capacity(self.arguments.len()),
        };
        for (position, argument) in self.arguments.iter().enumerate() {
            let walked = match self.passings.get(position) {
                Some(passing) if passing.takes_the_place() => {
                    PlaceWalk::new(walk).walk(&argument.value, evaluated.end)
                }
                _ => {
                    let read = walk.expr(&argument.value, evaluated.end);
                    WalkedPlace {
                        end: read.end,
                        held: PlaceHoldings::from(read.held),
                    }
                }
            };
            evaluated.end = walked.end;
            evaluated.held.push(walked.held);
        }
        evaluated
    }

    pub fn pass(&self, held: Vec<PlaceHoldings>, lender: &mut Lender<'_>) -> Vec<PassedHoldings> {
        self.arguments
            .iter()
            .zip(&self.passings)
            .zip(held)
            .map(|((argument, passing), held)| {
                let passed = passing.pass(PassedArgument::new(argument, held), lender);
                lender.receive(&passed.received(), argument.value.span);
                passed
            })
            .collect()
    }
}
