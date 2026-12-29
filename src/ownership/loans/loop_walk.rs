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

struct BoundParameters {
    point: PointId,
    ends: Vec<PointId>,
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
        let started = self.bound(&lambda.params, arguments, at);
        self.end_each_first_value(&lambda.params, at, &started.ends);
        let head = self.walk.builder().join(&[started.point]);
        self.walk.builder().loops().enter(head, &lambda.params);
        let body = self.walk.block(&lambda.body, head);
        self.walk.builder().loops().leave();
        body
    }

    fn end_each_first_value(&mut self, parameters: &[TypedBinder], at: PointId, ends: &[PointId]) {
        let begins = std::iter::once(&at).chain(ends);
        for ((parameter, begun), ended) in parameters.iter().zip(begins).zip(ends) {
            self.walk.end_let(parameter, *begun, *ended);
        }
    }

    pub fn recur(mut self, arguments: &'w [TypedArgument], at: PointId) -> Walked {
        let Some(parameters) = self.walk.builder().loops().innermost_parameters() else {
            return Walked::at(at);
        };
        let again = self.bound(parameters, arguments, at);
        self.walk.builder().loops().return_to_innermost(again.point);
        Walked::at(again.point)
    }

    fn bound(
        &mut self,
        parameters: &'w [TypedBinder],
        arguments: &'w [TypedArgument],
        at: PointId,
    ) -> BoundParameters {
        let rules = self.walk.rules();
        let passings = arguments
            .iter()
            .zip(parameters)
            .map(|(argument, parameter)| FittedPassing::new(argument, &parameter.into(), rules))
            .collect();
        let values = ArgumentValues::new(passings);
        let evaluated = values.evaluate(self.walk, at);
        let outlived = OutlivedBorrows::new(rules);
        let builder = self.walk.builder();
        let point = builder.join(&[evaluated.end]);
        let passed = values.pass(evaluated.held, &mut builder.lender(point));
        for (parameter, passed) in parameters.iter().zip(passed) {
            let held = outlived.kept_as(&parameter.ty, passed.all());
            builder.define(point, parameter, &held);
        }
        BoundParameters {
            point,
            ends: evaluated.ends,
        }
    }
}
