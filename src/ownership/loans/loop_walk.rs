use super::argument_passing::Passing;
use super::argument_values::ArgumentValues;
use super::block_walk::BlockWalk;
use super::drop_scope::{ScopeLocal, ScopeStart};
use super::expression_walk::ExpressionWalk;
use super::holdings::Holdings;
use super::lent_temporaries::LentTemporaries;
use super::lent_temporary_value::{LentTemporaryValue, TemporaryBorrower};
use super::loop_heads::LoopHead;
use super::passed_holdings::PassedHoldings;
use super::point_id::PointId;
use super::scope_end::{Yielding, YieldingForm};
use super::walked::Walked;
use crate::core::BindingId;
use crate::ownership::copied_parameters::CopiedParameters;
use crate::types::{NextValue, TypedArgument, TypedBinder, TypedExprKind, TypedLambda, TypedLeaf};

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
        let mut scopes = self.walk.builder().scopes();
        let started = scopes.end(initial, started);
        let turn = scopes.start();
        let body = self.turns(turn, lambda, started);
        let yielding = Yielding {
            tail: lambda.body.tail(),
            form: YieldingForm::Loop,
        };
        (self.walk.builder().scopes()).end_yielding(turn, body, yielding)
    }

    pub fn tail_loop(mut self, lambda: &'w TypedLambda) -> Walked {
        let turn = self.walk.builder().scopes().start();
        self.turns(turn, lambda, PointId::ENTRY)
    }

    fn turns(&mut self, turn: ScopeStart, lambda: &'w TypedLambda, at: PointId) -> Walked {
        let rules = self.walk.rules();
        for parameter in &lambda.params {
            (self.walk.builder().scopes()).declare(ScopeLocal::of(parameter, rules));
        }
        let head = self.walk.builder().join(&[at]);
        self.walk.builder().loops().enter(LoopHead {
            point: head,
            parameters: &lambda.params,
            turn,
        });
        let body = BlockWalk::new(self.walk).items(&lambda.body, head);
        self.walk.builder().loops().leave();
        body
    }

    pub fn recur(mut self, arguments: &'w [TypedArgument], at: PointId) -> Walked {
        let Some(innermost) = self.walk.builder().loops().innermost() else {
            return Walked::at(at);
        };
        let bound = self.rebound(innermost.parameters, arguments, at);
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
        let passings = (arguments.iter().zip(parameters))
            .map(|(argument, parameter)| <dyn Passing>::of(argument, Some(&parameter.ty), rules))
            .collect();
        let (point, passed) = self.passed(arguments, passings, at);
        self.define(point, parameters, passed);
        point
    }

    fn rebound(
        &mut self,
        parameters: &'w [TypedBinder],
        arguments: &'w [TypedArgument],
        at: PointId,
    ) -> PointId {
        let rules = self.walk.rules();
        let passings = (arguments.iter().zip(parameters))
            .map(|(argument, parameter)| {
                <dyn Passing>::into_next_turn(argument, &parameter.ty, rules)
            })
            .collect();
        let (point, mut passed) = self.passed(arguments, passings, at);
        let lent = (passed.iter_mut().zip(arguments).zip(parameters))
            .filter(|((_, argument), parameter)| {
                !NextValue::new(argument, &parameter.ty).is_written_through()
            })
            .map(|(lent, _)| lent);
        self.lend_temporaries(lent, point);
        self.define(point, parameters, passed);
        point
    }

    fn passed(
        &mut self,
        arguments: &'w [TypedArgument],
        passings: Vec<&'static dyn Passing>,
        at: PointId,
    ) -> (PointId, Vec<PassedHoldings>) {
        let stored = self.walk.rules().stored_references();
        let values = ArgumentValues::new(arguments, passings, stored);
        let evaluated = values.evaluate(self.walk, at);
        let builder = self.walk.builder();
        let point = builder.join(&[evaluated.end]);
        let passed = values.pass(evaluated.held, &mut builder.lender(point));
        (point, passed)
    }

    fn lend_temporaries<'p>(
        &mut self,
        lent: impl Iterator<Item = (&'p mut PassedHoldings, &'w TypedArgument)>,
        point: PointId,
    ) {
        let temporaries = LentTemporaries::from(self.walk.rules());
        for (passed, argument) in lent {
            if let Some(temporary) = temporaries.lent_by(argument) {
                let lent = LentTemporaryValue {
                    built: temporary.span,
                    borrower: TemporaryBorrower::WrittenRef,
                };
                passed.lend(self.walk.builder().lender(point).lend_temporary(lent));
            }
        }
    }

    fn define(&mut self, point: PointId, parameters: &[TypedBinder], passed: Vec<PassedHoldings>) {
        let rules = self.walk.rules();
        let holding = rules.borrow_holding_types();
        let copied = CopiedParameters::from(rules);
        for (parameter, passed) in parameters.iter().zip(passed) {
            let held = if holding.include(&parameter.ty) && !copied.include(parameter) {
                Holdings::from(passed)
            } else {
                Holdings::default()
            };
            self.walk.builder().define(point, parameter, &held);
        }
    }
}
