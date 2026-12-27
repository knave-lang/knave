use super::argument_passing::{PassedArgument, Passing};
use super::evaluated_argument::{ArgumentValue, EvaluatedArgument};
use super::expression_walk::ExpressionWalk;
use super::lender::Lender;
use super::passed_holdings::PassedHoldings;
use super::point_id::PointId;
use super::stored_references::StoredReferences;
use crate::types::TypedArgument;

pub struct ArgumentValues<'w> {
    arguments: &'w [TypedArgument],
    passings: Vec<&'static dyn Passing>,
    stored: StoredReferences<'w>,
}

pub struct EvaluatedArguments {
    pub end: PointId,
    pub arguments: Vec<EvaluatedArgument>,
}

impl<'w> ArgumentValues<'w> {
    pub fn new(
        arguments: &'w [TypedArgument],
        passings: Vec<&'static dyn Passing>,
        stored: StoredReferences<'w>,
    ) -> Self {
        Self {
            arguments,
            passings,
            stored,
        }
    }

    pub fn evaluate(&self, walk: &mut dyn ExpressionWalk<'w>, at: PointId) -> EvaluatedArguments {
        let mut evaluated = EvaluatedArguments {
            end: at,
            arguments: Vec::with_capacity(self.arguments.len()),
        };
        for position in 0..self.arguments.len() {
            let argument = self.evaluate_one(position, walk, evaluated.end);
            evaluated.end = argument.evaluated_at;
            evaluated.arguments.push(argument);
        }
        evaluated
    }

    fn evaluate_one(
        &self,
        position: usize,
        walk: &mut dyn ExpressionWalk<'w>,
        at: PointId,
    ) -> EvaluatedArgument {
        let argument = &self.arguments[position];
        let passing = self.passings.get(position);
        let walked = match passing {
            Some(passing) if passing.takes_the_place() => {
                walk.place_root(passing.evaluated_value(argument), at)
            }
            _ => walk.expr(&argument.value, at),
        };
        let value = match passing {
            Some(passing) if !passing.waits_for_the_call() => ArgumentValue::Lent(passing.pass(
                PassedArgument::new(argument, walked.held, &self.stored),
                &mut walk.builder().lender(walked.end),
            )),
            _ => ArgumentValue::Waiting(walked.held),
        };
        EvaluatedArgument {
            evaluated_at: walked.end,
            value,
        }
    }

    pub fn pass(
        &self,
        evaluated: Vec<EvaluatedArgument>,
        lender: &mut Lender<'_>,
    ) -> Vec<PassedHoldings> {
        self.arguments
            .iter()
            .zip(&self.passings)
            .zip(evaluated)
            .map(|((argument, passing), evaluated)| {
                let passed = match evaluated.value {
                    ArgumentValue::Lent(passed) => passed,
                    ArgumentValue::Waiting(held) => {
                        passing.pass(PassedArgument::new(argument, held, &self.stored), lender)
                    }
                };
                lender.receive(&passed.all(), evaluated.evaluated_at, argument.value.span);
                passed
            })
            .collect()
    }
}
