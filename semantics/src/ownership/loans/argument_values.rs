use super::body_builder::BodyBuilder;
use super::expression_walk::ExpressionWalk;
use super::fitted_passing::FittedPassing;
use super::holdings::Holdings;
use super::passed_holdings::PassedHoldings;
use super::pending::PendingPoints;
use super::place_holdings::PlaceHoldings;
use super::place_walk::{PlaceWalk, WalkedPlace};
use super::point_id::PointId;
use super::scopes::temporaries::lent_temporary::LentTemporary;
use super::walks::block_walk::BlockWalk;
use crate::source::Span;
use crate::types::{Borrow, TypedArgument, TypedExpr, TypedExprKind};

pub struct ArgumentValues<'w> {
    passings: Vec<FittedPassing<'w>>,
    callee: Option<&'w TypedExpr>,
}

pub struct EvaluatedArguments {
    pub end: PointId,
    pub operands: Vec<WalkedPlace>,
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
            operands: Vec::with_capacity(self.passings.len()),
        };
        for (position, passing) in self.passings.iter().enumerate() {
            let walked = self.operand((position, passing), walk, evaluated.end);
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
            let operand = self.operand((position, &self.passings[position]), walk, end);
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
        &self,
        (position, passing): (usize, &FittedPassing<'w>),
        walk: &mut dyn ExpressionWalk<'w>,
        at: PointId,
    ) -> WalkedPlace {
        let value = passing.evaluated_value();
        if passing.takes_the_place() {
            PlaceWalk::new(walk).walk(value, at)
        } else {
            self.read((position, value), walk, at)
        }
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
        operands: Vec<WalkedPlace>,
        (builder, point): (&mut BodyBuilder<'w>, PointId),
    ) -> Vec<PassedHoldings> {
        (self.passings.iter().zip(operands))
            .map(|(passing, operand)| {
                let argument = passing.argument();
                let temporary = Self::lent_temporary(argument)
                    .map_or_else(Holdings::default, |lent| lent.lend(builder.scopes()));
                let passed = passing.pass((operand.held, temporary), &mut builder.lender(point));
                let pending = PendingPoints::until_the_call(operand.end, point);
                Self::receive(&passed.received(), pending, (builder, argument.value.span));
                passed
            })
            .collect()
    }

    fn lent_temporary(argument: &'w TypedArgument) -> Option<LentTemporary<'w>> {
        matches!(argument.borrow, Borrow::Shared | Borrow::Mutable)
            .then(|| LentTemporary::behind(&argument.value))
            .flatten()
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
