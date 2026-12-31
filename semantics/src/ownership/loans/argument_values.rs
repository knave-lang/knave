use super::body_builder::BodyBuilder;
use super::expression_walk::ExpressionWalk;
use super::fitted_passing::FittedPassing;
use super::holdings::Holdings;
use super::passed_holdings::PassedHoldings;
use super::passing::CallPoints;
use super::pending::{PendingPoints, PointRange};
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
            let walked = Self::operand(passing, walk, evaluated.end);
            evaluated.end = walked.end;
            evaluated.operands.push(walked);
        }
        evaluated
    }

    pub fn lend_a_written_mut_at_the_call(&self) -> bool {
        self.passings.iter().any(FittedPassing::is_lent_at_the_call)
    }

    pub fn evaluate_in(
        &self,
        order: &[usize],
        walk: &mut dyn ExpressionWalk<'w>,
        at: PointId,
    ) -> EvaluatedArguments {
        let mut end = at;
        let mut operands: Vec<(usize, WalkedPlace)> = Vec::with_capacity(order.len());
        for &position in order {
            if let Some((before, _)) = operands.last() {
                end = self.passings[*before].claimed(walk.builder(), end);
            }
            let operand = Self::operand(&self.passings[position], walk, end);
            end = operand.end;
            operands.push((position, operand));
        }
        operands.sort_by_key(|(position, _)| *position);
        EvaluatedArguments {
            end,
            operands: operands.into_iter().map(|(_, operand)| operand).collect(),
        }
    }

    fn operand(
        passing: &FittedPassing<'w>,
        walk: &mut dyn ExpressionWalk<'w>,
        at: PointId,
    ) -> WalkedPlace {
        let value = passing.evaluated_value();
        if passing.takes_the_place() {
            PlaceWalk::new(walk).walk(value, at)
        } else {
            Self::read(value, walk, at)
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
        operands: Vec<WalkedPlace>,
        (builder, call): (&mut BodyBuilder<'_>, CallPoints),
    ) -> Vec<PassedHoldings> {
        (self.passings.iter().zip(operands))
            .map(|(passing, operand)| {
                let passed = passing.pass(operand.held, (&mut *builder, call));
                let pending = PendingPoints::until_the_call(operand.end, call.received());
                let span = passing.argument().value.span;
                Self::receive(&passed.received(), pending, (builder, span));
                let through_the_change = PointRange::at(call.changed());
                (builder.locals().pending()).carry(&passed.received(), through_the_change);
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
