use super::argument_values::ArgumentValues;
use super::expression_walk::ExpressionWalk;
use super::fitted_passing::FittedPassing;
use super::outlived_borrows::OutlivedBorrows;
use super::point_id::PointId;
use super::walked::Walked;
use crate::types::{TypedArgument, TypedBinder, TypedLambda};

pub struct LoopWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
}

impl<'c, 'w> LoopWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>) -> Self {
        Self { walk }
    }

    pub fn repeated(
        mut self,
        lambda: &'w TypedLambda,
        arguments: &'w [TypedArgument],
        at: PointId,
    ) -> Walked {
        let started = self.bound(lambda.params.iter().zip(arguments).collect(), at);
        let head = self.walk.builder().join(&[started]);
        self.walk.builder().loops().enter(head, &lambda.params);
        let body = self.walk.block(&lambda.body, head);
        self.walk.builder().loops().leave();
        body
    }

    pub fn recur(mut self, arguments: &'w [TypedArgument], at: PointId) -> Walked {
        let Some(parameters) = self.walk.builder().loops().innermost_parameters() else {
            return Walked::at(at);
        };
        let kept = self.walk.rules().kept_reads().borrows();
        let read = (parameters.iter().zip(arguments))
            .filter(|(parameter, argument)| kept.recur_reads(argument, parameter))
            .collect();
        let again = self.bound(read, at);
        self.walk.builder().loops().return_to_innermost(again);
        let never_reached = self.walk.builder().join(&[]);
        Walked::at(never_reached)
    }

    fn bound(&mut self, given: Vec<(&'w TypedBinder, &'w TypedArgument)>, at: PointId) -> PointId {
        let rules = self.walk.rules();
        let passings = (given.iter())
            .map(|(parameter, argument)| FittedPassing::new(argument, &(*parameter).into(), rules))
            .collect();
        let values = ArgumentValues::new(passings);
        let evaluated = values.evaluate(self.walk, at);
        let outlived = OutlivedBorrows::new(rules);
        let builder = self.walk.builder();
        let point = builder.join(&[evaluated.end]);
        let passed = values.pass(evaluated.operands, (&mut *builder, point));
        for ((parameter, _), passed) in given.into_iter().zip(passed) {
            let held = outlived.kept_as(&parameter.ty, passed.all());
            builder.define(point, parameter.into(), &held);
        }
        point
    }
}
