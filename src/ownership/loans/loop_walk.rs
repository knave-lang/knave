use super::argument_values::ArgumentValues;
use super::expression_walk::ExpressionWalk;
use super::fitted_passing::FittedPassing;
use super::outlived_borrows::OutlivedBorrows;
use super::point_id::PointId;
use super::scope_walk::ScopeWalk;
use super::value_events::ValueEvent;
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
        let body = self.walk.block(&lambda.body, head);
        self.walk.builder().loops().leave();
        let parameters: Vec<&TypedBinder> = lambda.params.iter().collect();
        ScopeWalk::new(self.walk).ended(body, &parameters)
    }

    pub fn recur(mut self, arguments: &'w [TypedArgument], at: PointId) -> Walked {
        let Some(parameters) = self.walk.builder().loops().innermost_parameters() else {
            return Walked::at(at);
        };
        let again = self.bound(parameters, arguments, at);
        self.drop_replaced(parameters, again);
        self.walk.builder().loops().return_to_innermost(again);
        Walked::at(again)
    }

    fn drop_replaced(&mut self, parameters: &'w [TypedBinder], at: PointId) {
        let reads = &self.walk.rules().types().destructor_reads;
        for parameter in parameters {
            if reads.follow_the_scope_of(parameter) {
                let events = &mut self.walk.builder().exits().drops.events;
                events.record(parameter.binding, ValueEvent::Dropped, at);
            }
        }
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
