use super::adjusted_argument::AdjustedArgument;
use super::argument_values::ArgumentValues;
use super::expression_walk::ExpressionWalk;
use super::holdings::Holdings;
use super::known_closure::{KnownClosure, ParameterLifetimes};
use super::point_id::PointId;
use super::walked::Walked;
use crate::types::{TypedArgument, TypedBinder, TypedLambda};

pub struct LoopWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
    parameters: ParameterLifetimes,
}

impl<'c, 'w> LoopWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>) -> Self {
        Self {
            walk,
            parameters: ParameterLifetimes::Separate,
        }
    }

    pub fn called(
        self,
        closure: KnownClosure<'w>,
        arguments: &'w [TypedArgument],
        at: PointId,
    ) -> Walked {
        let entered = Self {
            parameters: closure.parameters,
            ..self
        };
        let kept = closure.kept_whole(entered.walk.rules().ties().of_results());
        let body = entered.repeated(closure.lambda, arguments, at);
        Walked::holding(body.end, body.held.merged(kept))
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
        body
    }

    pub fn recur(mut self, arguments: &'w [TypedArgument], at: PointId) -> Walked {
        let Some(parameters) = self.walk.builder().loops().innermost_parameters() else {
            return Walked::at(at);
        };
        let again = self.bound(parameters, arguments, at);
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
        let arguments = arguments
            .iter()
            .zip(parameters)
            .map(|(argument, parameter)| {
                AdjustedArgument::new(argument, Some(&parameter.ty), rules)
            })
            .collect();
        let values = ArgumentValues::new(arguments, self.walk.argument_rules());
        let evaluated = values.evaluate(self.walk, at);
        let builder = self.walk.builder();
        let point = builder.join(&[evaluated.end]);
        let held = values.held(evaluated.held.clone(), builder.changes());
        let passed = values.pass(held, &mut builder.lender(point));
        let evaluated = values.marked_when_copied(evaluated.held, builder.changes());
        for ((parameter, passed), evaluated) in parameters.iter().zip(passed).zip(evaluated) {
            let taken = self.parameters.taken(Holdings::from(passed), evaluated);
            let received = self
                .parameters
                .received(taken, parameter, builder.changes());
            builder.define(point, parameter, &received);
        }
        point
    }
}
