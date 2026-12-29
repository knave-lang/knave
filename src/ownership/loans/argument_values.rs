use super::body_builder::BodyBuilder;
use super::expression_walk::ExpressionWalk;
use super::fitted_passing::FittedPassing;
use super::passed_holdings::PassedHoldings;
use super::place_holdings::PlaceHoldings;
use super::place_walk::{PlaceWalk, WalkedPlace};
use super::point_id::PointId;
use super::point_range::PointRange;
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
            let value = &passing.argument().value;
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
                let mut lender = builder.lender(point);
                let passed = passing.pass(operand.held, &mut lender);
                lender.receive(&passed.received(), passing.argument().value.span);
                let pending = PointRange::new(operand.end, point);
                (builder.locals().pending()).hold(&passed.received(), pending);
                passed
            })
            .collect()
    }
}
