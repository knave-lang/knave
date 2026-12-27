use super::argument_passing::{Passing, Receiver, Stays};
use super::argument_values::ArgumentValues;
use super::expression_walk::ExpressionWalk;
use super::next_pass::NextPass;
use super::point_id::PointId;
use super::value_target::ValueTarget;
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
        let first = self.first_values(&lambda.params, arguments);
        let started = self.bound(&lambda.params, first, at);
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
        let next = self.next_values(parameters, arguments);
        let bound = self.bound(parameters, next, at);
        let pass = NextPass::new(parameters, arguments);
        let again = pass.change_parameters_after(self.walk.builder(), bound);
        let builder = self.walk.builder();
        let left = (builder.loops().open_locals())
            .map_or_else(Vec::new, |locals| locals.bindings().to_vec());
        let dropped = builder.evaluation().drop_opaque_holders(&left, again);
        builder.loops().return_to_innermost(dropped);
        Walked::unreached(builder)
    }

    fn first_values(
        &self,
        parameters: &'w [TypedBinder],
        arguments: &'w [TypedArgument],
    ) -> ArgumentValues<'w> {
        let rules = self.walk.rules();
        let passings = (arguments.iter().zip(parameters))
            .map(|(argument, parameter)| {
                let receiver = Receiver {
                    parameter: Some(&parameter.ty),
                    target: ValueTarget::Binder(parameter.binding),
                };
                <dyn Passing>::of(argument, &receiver, rules)
            })
            .collect();
        ArgumentValues::new(arguments, passings, rules.stored_references())
    }

    fn next_values(
        &self,
        parameters: &'w [TypedBinder],
        arguments: &'w [TypedArgument],
    ) -> ArgumentValues<'w> {
        let rules = self.walk.rules();
        let passings = (arguments.iter().zip(parameters))
            .map(|(argument, parameter)| {
                if argument.passes_local(parameter.binding) {
                    return &Stays as &dyn Passing;
                }
                let receiver = Receiver {
                    parameter: Some(&parameter.ty),
                    target: ValueTarget::Value,
                };
                <dyn Passing>::of(argument, &receiver, rules)
            })
            .collect();
        ArgumentValues::new(arguments, passings, rules.stored_references())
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
            builder.define(point, parameter, &passed.all());
        }
        point
    }
}
