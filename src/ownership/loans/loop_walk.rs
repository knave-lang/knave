use super::argument_passing::Passing;
use super::argument_values::ArgumentValues;
use super::block_walk::BlockWalk;
use super::drop_scope::ScopeLocal;
use super::expression_walk::ExpressionWalk;
use super::holdings::Holdings;
use super::loop_heads::LoopHead;
use super::point_id::PointId;
use super::scope_end::{Yielding, YieldingForm};
use super::walked::Walked;
use crate::core::BindingId;
use crate::types::{TypedArgument, TypedBinder, TypedExprKind, TypedLambda, TypedLeaf};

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
        let initial = self.walk.builder().scopes().start();
        let started = self.bound(&lambda.params, arguments, at);
        let rules = self.walk.rules();
        let mut scopes = self.walk.builder().scopes();
        let started = scopes.end(initial, started);
        let turn = scopes.start();
        for parameter in &lambda.params {
            scopes.declare(ScopeLocal::of(parameter, rules));
        }
        let head = self.walk.builder().join(&[started]);
        self.walk.builder().loops().enter(LoopHead {
            point: head,
            parameters: &lambda.params,
            turn,
        });
        let body = BlockWalk::new(self.walk).items(&lambda.body, head);
        self.walk.builder().loops().leave();
        let yielding = Yielding {
            tail: lambda.body.tail(),
            form: YieldingForm::Loop,
        };
        (self.walk.builder().scopes()).end_yielding(turn, body, yielding)
    }

    pub fn recur(mut self, arguments: &'w [TypedArgument], at: PointId) -> Walked {
        let Some(innermost) = self.walk.builder().loops().innermost() else {
            return Walked::at(at);
        };
        let bound = self.bound(innermost.parameters, arguments, at);
        let kept = Self::passed_unchanged(innermost.parameters, arguments);
        let again = (self.walk.builder().scopes()).repeat(innermost.turn, bound, &kept);
        self.walk.builder().loops().return_to_innermost(again);
        Walked::at(again)
    }

    fn passed_unchanged(parameters: &[TypedBinder], arguments: &[TypedArgument]) -> Vec<BindingId> {
        (parameters.iter().zip(arguments))
            .map(|(parameter, argument)| (parameter.binding, &argument.value.kind))
            .filter(|(parameter, value)| {
                matches!(value, TypedExprKind::Leaf(TypedLeaf::Local(passed)) if passed == parameter)
            })
            .map(|(parameter, _)| parameter)
            .collect()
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
            let held = if rules.borrow_holding_types().include(&parameter.ty) {
                passed.into_all()
            } else {
                Holdings::default()
            };
            builder.define(point, parameter, &held);
        }
        point
    }
}
