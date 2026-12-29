use super::argument_passing::Passing;
use super::argument_values::ArgumentValues;
use super::drop_scopes::{DropScopes, EndedScopes, LeftValue};
use super::expression_walk::ExpressionWalk;
use super::extended_temporaries::ExtendedTemporaries;
use super::holdings::Holdings;
use super::point_id::PointId;
use super::scope_form::ScopeForm;
use super::scope_notes::ScopeNote;
use super::walked::Walked;
use crate::types::{TailCalls, TypedArgument, TypedBinder, TypedLambda};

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
        self.scopes().enter(ScopeForm::Turns);
        if TailCalls::of(None, lambda).repeat() {
            self.scopes().note(ScopeNote::Repeated(&lambda.body));
        }
        let started = self.started(lambda, arguments, at);
        let head = self.walk.builder().join(&[started]);
        self.walk.builder().loops().enter(head, &lambda.params);
        let body = self.walk.block(&lambda.body, head);
        self.walk.builder().loops().leave();
        self.scopes().leave(&body, lambda.body.tail().into());
        body
    }

    fn started(
        &mut self,
        lambda: &'w TypedLambda,
        arguments: &'w [TypedArgument],
        at: PointId,
    ) -> PointId {
        for argument in arguments {
            let extended = ExtendedTemporaries::of(&argument.value, self.walk.rules());
            self.scopes().note(ScopeNote::Extended(extended));
        }
        self.scopes().enter(ScopeForm::Operand);
        let started = self.bound(&lambda.params, arguments, at);
        self.scopes().leave(&started, LeftValue::Unused);
        for parameter in &lambda.params {
            self.scopes().declare(parameter);
        }
        started.end
    }

    pub fn recur(mut self, arguments: &'w [TypedArgument], at: PointId) -> Walked {
        let Some(parameters) = self.walk.builder().loops().innermost_parameters() else {
            return Walked::at(at);
        };
        self.scopes().enter(ScopeForm::Operand);
        let assigned = self.bound(parameters, arguments, at);
        let left = Self::left_by_assigning(parameters, arguments);
        self.scopes().leave(&assigned, left);
        let again = Walked::at(assigned.end);
        self.scopes().end_open(EndedScopes::InTurn, &again);
        self.walk.builder().loops().return_to_innermost(again.end);
        again
    }

    fn left_by_assigning(
        parameters: &[TypedBinder],
        arguments: &[TypedArgument],
    ) -> LeftValue<'static> {
        let changed = (parameters.iter().zip(arguments))
            .filter(|(parameter, argument)| !argument.passes_local(parameter.binding))
            .count();
        if changed > 1 {
            LeftValue::Assigned
        } else {
            LeftValue::Unused
        }
    }

    fn bound(
        &mut self,
        parameters: &'w [TypedBinder],
        arguments: &'w [TypedArgument],
        at: PointId,
    ) -> Walked {
        let rules = self.walk.rules();
        let passings = arguments
            .iter()
            .zip(parameters)
            .map(|(argument, parameter)| {
                <dyn Passing>::to_the_next_turn(argument, parameter, rules)
            })
            .collect();
        let values = ArgumentValues::new(arguments, passings, rules.stored_references());
        let evaluated = values.evaluate(self.walk, at);
        let builder = self.walk.builder();
        let point = builder.join(&[evaluated.end]);
        let passed = values.pass(evaluated.held, builder, point);
        let mut bound = Holdings::default();
        for (position, passed) in passed.into_iter().enumerate() {
            let parameter = &parameters[position];
            if !arguments[position].passes_local(parameter.binding) {
                let held = passed.into_all();
                builder.define(point, parameter, &held);
                bound = bound.merged(held);
            }
        }
        Walked::holding(point, bound)
    }

    fn scopes(&mut self) -> &mut DropScopes<'w> {
        self.walk.builder().scopes()
    }
}
