use super::body_builder::BodyBuilder;
use super::expression_walk::ExpressionWalk;
use super::fitted_passing::FittedPassing;
use super::holdings::Holdings;
use super::passed_holdings::PassedHoldings;
use super::pending::PendingPoints;
use super::point_id::PointId;
use super::waiting::{ArgumentValue, CallWait, EvaluatedArgument};
use crate::source::Span;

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
            let argument = passing.evaluated(walk, evaluated.end);
            evaluated.end = argument.evaluated_at;
            evaluated.arguments.push(argument);
        }
        evaluated
    }

    pub fn lend_a_written_mut_at_the_call(&self) -> bool {
        self.passings.iter().any(FittedPassing::is_lent_at_the_call)
    }

    pub fn leave_their_written_order(&self, order: &[usize]) -> bool {
        !(order.iter())
            .filter(|position| !self.passings[**position].is_lent_at_the_call())
            .is_sorted()
    }

    pub fn evaluate_in(
        &self,
        order: &[usize],
        walk: &mut dyn ExpressionWalk<'w>,
        at: PointId,
    ) -> EvaluatedArguments {
        let mut end = at;
        let mut arguments: Vec<(usize, EvaluatedArgument)> = Vec::with_capacity(order.len());
        for &position in order {
            if let Some((before, _)) = arguments.last() {
                end = self.passings[*before].claimed(walk.builder(), end);
            }
            let argument = self.passings[position].evaluated(walk, end);
            end = argument.evaluated_at;
            arguments.push((position, argument));
        }
        arguments.sort_by_key(|(position, _)| *position);
        EvaluatedArguments {
            end,
            arguments: (arguments.into_iter())
                .map(|(_, argument)| argument)
                .collect(),
        }
    }

    pub fn pass(
        &self,
        evaluated: Vec<EvaluatedArgument>,
        (builder, called_at): (&mut BodyBuilder<'_>, PointId),
    ) -> Vec<PassedHoldings> {
        (self.passings.iter().zip(evaluated))
            .map(|(passing, evaluated)| {
                let wait = CallWait {
                    evaluated_at: evaluated.evaluated_at,
                    called_at,
                };
                let passed = match evaluated.value {
                    ArgumentValue::Passed(passed) => passed,
                    ArgumentValue::Waiting(held) => {
                        passing.pass(held, &mut builder.lender(called_at))
                    }
                };
                Self::receive(&passed.received(), wait, (builder, passing.span()));
                passed
            })
            .collect()
    }

    fn receive(received: &Holdings, wait: CallWait, (builder, span): (&mut BodyBuilder<'_>, Span)) {
        if received.is_empty() {
            return;
        }
        (builder.lender(wait.called_at)).receive(received, wait, span);
        let pending = PendingPoints::until_the_call(wait.evaluated_at, wait.called_at);
        (builder.locals().pending()).hold(received, pending);
    }
}
