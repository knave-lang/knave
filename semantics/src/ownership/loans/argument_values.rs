use super::body_builder::BodyBuilder;
use super::expression_walk::ExpressionWalk;
use super::fitted_passing::FittedPassing;
use super::holdings::Holdings;
use super::passed_holdings::PassedHoldings;
use super::pending::PendingPoints;
use super::place_holdings::PlaceHoldings;
use super::place_walk::{PlaceWalk, WalkedPlace};
use super::point_id::PointId;
use crate::source::Span;
use crate::types::TypedExpr;

pub struct ArgumentValues<'w> {
    passings: Vec<FittedPassing<'w>>,
}

pub struct EvaluatedArguments {
    pub end: PointId,
    pub operands: Vec<WalkedPlace>,
}

impl<'w> ArgumentValues<'w> {
    pub fn new(passings: Vec<FittedPassing<'w>>) -> Self {
        Self { passings }
    }

    pub fn evaluate(&self, walk: &mut dyn ExpressionWalk<'w>, at: PointId) -> EvaluatedArguments {
        let mut evaluated = EvaluatedArguments {
            end: at,
            operands: Vec::with_capacity(self.passings.len()),
        };
        for passing in &self.passings {
            let value = passing.evaluated_value();
            let walked = if passing.takes_the_place() {
                PlaceWalk::new(walk).walk(value, evaluated.end)
            } else {
                Self::read(value, walk, evaluated.end)
            };
            evaluated.end = walked.end;
            evaluated.operands.push(walked);
        }
        evaluated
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
        operands: Vec<WalkedPlace>,
        (builder, point): (&mut BodyBuilder<'_>, PointId),
    ) -> Vec<PassedHoldings> {
        (self.passings.iter().zip(operands))
            .map(|(passing, operand)| {
                let passed = passing.pass(operand.held, &mut builder.lender(point));
                let pending = PendingPoints::until_the_call(operand.end, point);
                let span = passing.argument().value.span;
                Self::receive(&passed.received(), pending, (builder, span));
                passed
            })
            .collect()
    }

    fn receive(
        received: &Holdings,
        pending: PendingPoints,
        (builder, span): (&mut BodyBuilder<'_>, Span),
    ) {
        if received.is_empty() {
            return;
        }
        (builder.lender(pending.of_values().last())).receive(received, span);
        (builder.locals().pending()).hold(received, pending);
    }
}
