use super::argument_values::ArgumentValues;
use super::expression_walk::ExpressionWalk;
use super::fitted_passing::FittedPassing;
use super::holdings::Holdings;
use super::outlived_borrows::OutlivedBorrows;
use super::point_id::PointId;
use super::scopes::drop_scopes::{DropScopes, EndedScopes, LeftValue};
use super::scopes::scope_form::ScopeForm;
use super::scopes::scope_notes::ScopeNote;
use super::scopes::temporaries::extended_temporaries::ExtendedTemporaries;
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
        self.scopes().leave(body.exit(), lambda.body.tail().into());
        body
    }

    fn started(
        &mut self,
        lambda: &'w TypedLambda,
        arguments: &'w [TypedArgument],
        at: PointId,
    ) -> PointId {
        for argument in arguments {
            let extended = ExtendedTemporaries::of_argument(argument, self.walk.rules());
            self.scopes().note(ScopeNote::Extended(extended));
        }
        self.scopes().enter(ScopeForm::Operand);
        let started = self.bound(&lambda.params, arguments, at);
        self.scopes().leave(started.exit(), LeftValue::Unused);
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
        self.scopes().leave(assigned.exit(), left);
        let ended = (assigned.end, &Holdings::default());
        self.scopes().end_open(EndedScopes::InTurn, ended);
        self.walk
            .builder()
            .loops()
            .return_to_innermost(assigned.end);
        let never_reached = self.walk.builder().join(&[]);
        Walked::at(never_reached)
    }

    fn left_by_assigning(
        parameters: &[TypedBinder],
        arguments: &[TypedArgument],
    ) -> LeftValue<'static> {
        if Self::changed(parameters, arguments).count() > 1 {
            LeftValue::Assigned
        } else {
            LeftValue::Unused
        }
    }

    fn changed<'e>(
        parameters: &'e [TypedBinder],
        arguments: &'e [TypedArgument],
    ) -> impl Iterator<Item = (&'e TypedBinder, &'e TypedArgument)> {
        (parameters.iter().zip(arguments))
            .filter(|(parameter, argument)| !argument.passes_local(parameter.binding))
    }

    fn bound(
        &mut self,
        parameters: &'w [TypedBinder],
        arguments: &'w [TypedArgument],
        at: PointId,
    ) -> Walked {
        let rules = self.walk.rules();
        let changed: Vec<_> = Self::changed(parameters, arguments).collect();
        let passings = (changed.iter())
            .map(|(parameter, argument)| FittedPassing::new(argument, &(*parameter).into(), rules))
            .collect();
        let values = ArgumentValues::new(passings);
        let evaluated = values.evaluate(self.walk, at);
        let outlived = OutlivedBorrows::new(rules);
        let builder = self.walk.builder();
        let point = builder.join(&[evaluated.end]);
        let passed = values.pass(evaluated.operands, (&mut *builder, point));
        let mut bound = Holdings::default();
        for ((parameter, argument), passed) in changed.into_iter().zip(passed) {
            self.walk.views().add_name(parameter, &argument.value);
            let held = outlived.kept_as(&parameter.ty, passed.all());
            (self.walk.builder()).define(point, parameter.into(), &held);
            bound = bound.merged(held);
        }
        Walked::holding(point, bound)
    }

    fn scopes(&mut self) -> &mut DropScopes<'w> {
        self.walk.builder().scopes()
    }
}
