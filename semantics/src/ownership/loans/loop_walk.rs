use super::argument_values::ArgumentValues;
use super::expression_walk::ExpressionWalk;
use super::fitted_passing::FittedPassing;
use super::outlived_borrows::OutlivedBorrows;
use super::path_ends::PathEnds;
use super::point_id::PointId;
use super::scope_walk::ScopeWalk;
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
        let started = self.bound(&lambda.params, arguments, at);
        let head = self.walk.builder().join(&[started]);
        self.walk.builder().loops().enter(head, &lambda.params);
        let parameters: Vec<&TypedBinder> = lambda.params.iter().collect();
        ScopeWalk::new(self.walk).open(&parameters);
        let body = self.walk.block(&lambda.body, head);
        let ended = ScopeWalk::new(self.walk).ended(body, &parameters);
        self.walk.builder().loops().leave();
        ended
    }

    pub fn recur(mut self, arguments: &'w [TypedArgument], at: PointId) -> Walked {
        let Some(parameters) = self.walk.builder().loops().innermost_parameters() else {
            let again = self.walk.builder().join(&[at]);
            return PathEnds::new(self.walk).repeated(again);
        };
        let again = self.bound(parameters, arguments, at);
        self.walk.builder().loops().return_to_innermost(again);
        PathEnds::new(self.walk).repeated(again)
    }

    fn bound(
        &mut self,
        parameters: &'w [TypedBinder],
        arguments: &'w [TypedArgument],
        at: PointId,
    ) -> PointId {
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
            self.walk.bind(point, parameter, &held);
        }
        point
    }
}
