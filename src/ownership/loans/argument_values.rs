use super::argument_passing::{PassedArgument, Passing};
use super::expression_walk::ExpressionWalk;
use super::holdings::Holdings;
use super::lender::Lender;
use super::passed_holdings::PassedHoldings;
use super::point_id::PointId;
use super::stored_references::StoredReferences;
use super::walked::Walked;
use crate::types::TypedArgument;

pub struct ArgumentValues<'w> {
    arguments: &'w [TypedArgument],
    passings: Vec<&'static dyn Passing>,
    stored: StoredReferences<'w>,
}

pub struct EvaluatedArguments {
    pub end: PointId,
    pub held: Vec<Holdings>,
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
            held: Vec::new(),
        };
        for (position, argument) in self.arguments.iter().enumerate() {
            let first = walk.builder().evaluation().next_point();
            let walked = match self.passings.get(position) {
                Some(passing) if !passing.reaches_the_emitted_rust() => Walked::at(evaluated.end),
                Some(passing) if passing.takes_the_place() => {
                    walk.place_root(&argument.value, evaluated.end)
                }
                _ => walk.take(&argument.value, evaluated.end),
            };
            let mut evaluation = walk.builder().evaluation();
            if evaluation.loans().lends_a_capture() {
                for earlier in &evaluated.held {
                    evaluation.keep_closures_since(first, earlier);
                }
            }
            evaluated.end = walked.end;
            evaluated.held.push(walked.held);
        }
        evaluated
    }

    pub fn pass(&self, held: Vec<Holdings>, lender: &mut Lender<'_>) -> Vec<PassedHoldings> {
        self.arguments
            .iter()
            .zip(&self.passings)
            .zip(held)
            .map(|((argument, passing), held)| {
                let passed =
                    passing.pass(PassedArgument::new(argument, held, &self.stored), lender);
                lender.receive(&passed.all(), argument.value.span);
                passed
            })
            .collect()
    }
}
