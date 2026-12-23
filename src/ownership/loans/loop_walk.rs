use super::argument_passing::Passing;
use super::argument_values::ArgumentValues;
use super::expression_walk::ExpressionWalk;
use super::loop_heads::LoopHead;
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
        let started = self.bound(&lambda.params, arguments, at);
        let head = self.walk.builder().join(&[started]);
        let turn = self.walk.builder().temporaries().start();
        self.walk.builder().loops().enter(LoopHead {
            point: head,
            parameters: &lambda.params,
            turn,
        });
        let body = self.walk.block(&lambda.body, head);
        self.walk.builder().loops().leave();
        self.walk.builder().temporaries().end_yielding(turn, body)
    }

    pub fn recur(mut self, arguments: &'w [TypedArgument], at: PointId) -> Walked {
        let Some(innermost) = self.walk.builder().loops().innermost() else {
            return Walked::at(at);
        };
        let bound = self.bound(innermost.parameters, arguments, at);
        let again = self.walk.builder().temporaries().end(innermost.turn, bound);
        self.walk.builder().loops().return_to_innermost(again);
        Walked::at(again)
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
            .map(|(argument, parameter)| <dyn Passing>::of(argument, Some(&parameter.ty), rules))
            .collect();
        let values = ArgumentValues::new(arguments, passings, rules.stored_references());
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
