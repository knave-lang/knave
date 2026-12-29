use super::argument_passing::{PassedArgument, Passing};
use super::block_walk::BlockWalk;
use super::body_builder::BodyBuilder;
use super::expression_walk::ExpressionWalk;
use super::holdings::Holdings;
use super::lent_temporary::LentTemporary;
use super::passed_holdings::PassedHoldings;
use super::point_id::PointId;
use super::stored_references::StoredReferences;
use super::walked::Walked;
use crate::types::{Borrow, TypedArgument, TypedExpr, TypedExprKind};

pub struct ArgumentValues<'w> {
    arguments: &'w [TypedArgument],
    passings: Vec<&'static dyn Passing>,
    stored: StoredReferences<'w>,
    callee: Option<&'w TypedExpr>,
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
            held: Vec::new(),
        };
        for (position, argument) in self.arguments.iter().enumerate() {
            let walked = match self.passings.get(position) {
                Some(passing) if !passing.is_evaluated() => Walked::at(evaluated.end),
                Some(passing) if passing.takes_the_place() => {
                    walk.place_root(&argument.value, evaluated.end)
                }
                _ if self.are_deferred_at(position, walk) => {
                    BlockWalk::new(walk).unlifted(&argument.value, evaluated.end)
                }
                _ => walk.expr(&argument.value, evaluated.end),
            };
            evaluated.end = walked.end;
            evaluated.held.push(walked.held);
        }
        evaluated
    }

    fn are_deferred_at(&self, position: usize, walk: &dyn ExpressionWalk<'w>) -> bool {
        !matches!(self.arguments[position].value.kind, TypedExprKind::Leaf(_))
            && (self.callee)
                .is_some_and(|callee| walk.rules().drops().calls().defers(callee, position))
    }

    pub fn pass(
        &self,
        held: Vec<Holdings>,
        builder: &mut BodyBuilder<'w>,
        point: PointId,
    ) -> Vec<PassedHoldings> {
        self.arguments
            .iter()
            .zip(&self.passings)
            .zip(held)
            .map(|((argument, passing), held)| {
                let argument_held = PassedArgument::new(argument, held, &self.stored);
                let passed = passing.pass(argument_held, &mut builder.lender(point));
                let passed = match Self::lent_temporary(argument) {
                    Some(temporary) => passed.lending(temporary.lend(builder, point)),
                    None => passed,
                };
                for part in passed.parts() {
                    (builder.lender(point)).receive(part, argument.value.span);
                }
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
