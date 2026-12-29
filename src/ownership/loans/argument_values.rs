use super::expression_walk::ExpressionWalk;
use super::fitted_passing::FittedPassing;
use super::lender::Lender;
use super::passed_holdings::PassedHoldings;
use super::place_holdings::PlaceHoldings;
use super::place_walk::{PlaceWalk, WalkedPlace};
use super::point_id::PointId;
use crate::types::TypedExpr;

pub struct ArgumentValues<'w> {
    passings: Vec<FittedPassing<'w>>,
}

pub struct EvaluatedArguments {
    pub end: PointId,
    pub held: Vec<PlaceHoldings>,
}

impl<'w> ArgumentValues<'w> {
    pub fn new(passings: Vec<FittedPassing<'w>>) -> Self {
        Self { passings }
    }

    pub fn evaluate(&self, walk: &mut dyn ExpressionWalk<'w>, at: PointId) -> EvaluatedArguments {
        let mut evaluated = EvaluatedArguments {
            end: at,
            held: Vec::with_capacity(self.passings.len()),
        };
        let pending = walk.builder().locals().pending().count();
        for passing in &self.passings {
            let value = &passing.argument().value;
            let walked = if passing.takes_the_place() {
                PlaceWalk::new(walk).walk(value, evaluated.end)
            } else {
                Self::read(value, walk, evaluated.end)
            };
            evaluated.end = walked.end;
            walk.builder().locals().pending().hold(walked.held.root());
            evaluated.held.push(walked.held);
        }
        walk.builder().locals().pending().release_to(pending);
        evaluated
    }

    fn read(value: &'w TypedExpr, walk: &mut dyn ExpressionWalk<'w>, at: PointId) -> WalkedPlace {
        let read = walk.expr(value, at);
        WalkedPlace {
            end: read.end,
            held: PlaceHoldings::from(read.held),
        }
    }

    pub fn pass(&self, held: Vec<PlaceHoldings>, lender: &mut Lender<'_>) -> Vec<PassedHoldings> {
        (self.passings.iter().zip(held))
            .map(|(passing, held)| {
                let passed = passing.pass(held, lender);
                lender.receive(&passed.received(), passing.argument().value.span);
                passed
            })
            .collect()
    }
}
