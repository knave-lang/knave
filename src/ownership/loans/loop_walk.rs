use super::argument_passing::{Passing, Receiver, Stays};
use super::argument_values::ArgumentValues;
use super::expression_walk::ExpressionWalk;
use super::next_pass::NextPass;
use super::path_end::PathEnd;
use super::point_id::PointId;
use super::value_target::ValueTarget;
use super::walked::Walked;
use crate::types::{TypedArgument, TypedBinder, TypedLambda};

pub struct LoopWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
    target: ValueTarget<'w>,
}

impl<'c, 'w> LoopWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>) -> Self {
        Self {
            walk,
            target: ValueTarget::Value,
        }
    }

    pub fn giving_to(self, target: ValueTarget<'w>) -> Self {
        Self { target, ..self }
    }

    pub fn repeated(
        mut self,
        lambda: &'w TypedLambda,
        arguments: &'w [TypedArgument],
        at: PointId,
    ) -> Walked {
        let first = self.first_values(&lambda.params, arguments);
        let started = self.bound(&lambda.params, first, at);
        let head = self.walk.builder().join(&[started]);
        self.walk.builder().loops().enter(head, &lambda.params);
        let body = self.walk.block(&lambda.body, self.target, head);
        self.walk.builder().loops().leave();
        body
    }

    pub fn recur(mut self, arguments: &'w [TypedArgument], at: PointId) -> Walked {
        let Some(parameters) = self.walk.builder().loops().innermost_parameters() else {
            return Walked::at(at);
        };
        let pass = NextPass::new(parameters, arguments);
        let next = self.next_values(&pass, parameters, arguments);
        let bound = self.bound(parameters, next, at);
        let again = pass.change_parameters_after(self.walk.builder(), bound);
        PathEnd::new(self.walk.builder(), again).return_to_the_loop()
    }

    fn first_values(
        &self,
        parameters: &'w [TypedBinder],
        arguments: &'w [TypedArgument],
    ) -> ArgumentValues<'w> {
        let passings = (parameters.iter().zip(arguments))
            .map(|(parameter, argument)| {
                let target = ValueTarget::Binder(parameter.binding);
                self.passing(argument, parameter, target)
            })
            .collect();
        self.values(arguments, passings)
    }

    fn next_values(
        &self,
        pass: &NextPass<'w>,
        parameters: &'w [TypedBinder],
        arguments: &'w [TypedArgument],
    ) -> ArgumentValues<'w> {
        let passings = (parameters.iter().zip(arguments).enumerate())
            .map(|(position, (parameter, argument))| {
                if pass.keeps(position) {
                    &Stays
                } else {
                    self.passing(argument, parameter, ValueTarget::Value)
                }
            })
            .collect();
        self.values(arguments, passings)
    }

    fn passing(
        &self,
        argument: &TypedArgument,
        parameter: &TypedBinder,
        target: ValueTarget<'_>,
    ) -> &'static dyn Passing {
        let receiver = Receiver {
            parameter: Some(&parameter.ty),
            target,
        };
        <dyn Passing>::of(argument, &receiver, self.walk.rules())
    }

    fn values(
        &self,
        arguments: &'w [TypedArgument],
        passings: Vec<&'static dyn Passing>,
    ) -> ArgumentValues<'w> {
        ArgumentValues::new(arguments, passings, self.walk.rules().stored_references())
    }

    fn bound(
        &mut self,
        parameters: &'w [TypedBinder],
        values: ArgumentValues<'w>,
        at: PointId,
    ) -> PointId {
        let evaluated = values.evaluate(self.walk, at);
        let builder = self.walk.builder();
        let point = builder.join(&[evaluated.end]);
        let passed = values.pass(evaluated.held, &mut builder.lender(point));
        for (parameter, passed) in parameters.iter().zip(passed) {
            builder.scopes().define(point, parameter, &passed.all());
        }
        point
    }
}
