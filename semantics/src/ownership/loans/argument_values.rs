use super::body_builder::BodyBuilder;
use super::expression_walk::ExpressionWalk;
use super::fitted_passing::FittedPassing;
use super::holdings::Holdings;
use super::passed_holdings::PassedHoldings;
use super::place_holdings::PlaceHoldings;
use super::place_walk::{PlaceWalk, WalkedPlace};
use super::point_id::PointId;
use super::scopes::lent_temporary::LentTemporary;
use super::walks::block_walk::BlockWalk;
use crate::types::{Borrow, TypedArgument, TypedExpr, TypedExprKind};

pub struct ArgumentValues<'w> {
    passings: Vec<FittedPassing<'w>>,
    callee: Option<&'w TypedExpr>,
}

pub struct EvaluatedArguments {
    pub end: PointId,
    pub held: Vec<PlaceHoldings>,
}

impl<'w> ArgumentValues<'w> {
    pub fn new(passings: Vec<FittedPassing<'w>>) -> Self {
        Self {
            passings,
            callee: None,
        }
    }

    pub fn passed_to(self, callee: &'w TypedExpr) -> Self {
        Self {
            callee: Some(callee),
            ..self
        }
    }

    pub fn evaluate(&self, walk: &mut dyn ExpressionWalk<'w>, at: PointId) -> EvaluatedArguments {
        let mut evaluated = EvaluatedArguments {
            end: at,
            held: Vec::with_capacity(self.passings.len()),
        };
        for (position, passing) in self.passings.iter().enumerate() {
            let value = &passing.argument().value;
            let walked = if passing.takes_the_place() {
                PlaceWalk::new(walk).walk(value, evaluated.end)
            } else {
                self.read((position, value), walk, evaluated.end)
            };
            evaluated.end = walked.end;
            evaluated.held.push(walked.held);
        }
        evaluated
    }

    fn read(
        &self,
        (position, value): (usize, &'w TypedExpr),
        walk: &mut dyn ExpressionWalk<'w>,
        at: PointId,
    ) -> WalkedPlace {
        let read = if self.defers((position, value), walk) {
            BlockWalk::new(walk).unlifted(value, at)
        } else {
            walk.expr(value, at)
        };
        WalkedPlace {
            end: read.end,
            held: PlaceHoldings::from(read.held),
        }
    }

    fn defers(
        &self,
        (position, value): (usize, &TypedExpr),
        walk: &dyn ExpressionWalk<'w>,
    ) -> bool {
        !matches!(value.kind, TypedExprKind::Leaf(_))
            && (self.callee)
                .is_some_and(|callee| walk.rules().drops().calls().defers(callee, position))
    }

    pub fn pass(
        &self,
        held: Vec<PlaceHoldings>,
        builder: &mut BodyBuilder<'w>,
        point: PointId,
    ) -> Vec<PassedHoldings> {
        (self.passings.iter().zip(held))
            .map(|(passing, held)| {
                let argument = passing.argument();
                let temporary = Self::lent_temporary(argument)
                    .map_or_else(Holdings::default, |lent| lent.lend(builder, point));
                let mut lender = builder.lender(point);
                let passed = passing.pass((held, temporary), &mut lender);
                lender.receive(&passed.received(), argument.value.span);
                passed
            })
            .collect()
    }

    fn lent_temporary(argument: &'w TypedArgument) -> Option<LentTemporary<'w>> {
        matches!(argument.borrow, Borrow::Shared | Borrow::Mutable)
            .then(|| LentTemporary::behind(&argument.value))
            .flatten()
    }
}
