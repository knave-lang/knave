use super::access::Move;
use super::argument_passing::{Passing, Receiver};
use super::argument_values::ArgumentValues;
use super::call_site::CallSite;
use super::expression_walk::ExpressionWalk;
use super::left_out::LeftOut;
use super::loan_place::LoanPlace;
use super::moved_part::MovedPart;
use super::moving::Moving;
use super::next_pass::NextPass;
use super::passed_holdings::PassedHoldings;
use super::point_id::PointId;
use super::value_target::ValueTarget;
use super::walked::Walked;
use crate::types::{Borrow, TypedArgument, TypedExprKind};

pub struct CallWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
    site: CallSite<'w>,
    next_pass: Option<NextPass<'w>>,
}

impl<'c, 'w> CallWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>, site: CallSite<'w>) -> Self {
        Self {
            walk,
            site,
            next_pass: None,
        }
    }

    pub fn before(self, next_pass: Option<NextPass<'w>>) -> Self {
        Self { next_pass, ..self }
    }

    pub fn walk(mut self, at: PointId) -> Walked {
        let called = self.called(at);
        match &self.next_pass {
            Some(pass) => {
                let end = pass.change_parameters_after(self.walk.builder(), called.end);
                Walked::holding(end, called.held)
            }
            None => called,
        }
    }

    fn called(&mut self, at: PointId) -> Walked {
        let (called, passed) = self.passed(at);
        for lent in self.site.arguments_lent_to_the_result(&passed) {
            (self.walk.builder().closures().results()).lend_by_a_call(lent.all());
        }
        let made = Walked::holding(called.end, self.site.result_holdings(called.held, passed));
        if !made.holds_nothing() && self.result_hides_a_value() {
            (self.walk.builder().closures().results()).hold(&made.held);
        }
        made
    }

    fn result_hides_a_value(&self) -> bool {
        let ties = self.walk.rules().ties();
        (ties.closures_in_the_result_of(self.site.callee()).hidden()).is_some()
    }

    pub fn passed(&mut self, at: PointId) -> (Walked, Vec<PassedHoldings>) {
        let rules = self.walk.rules();
        let called = self.walk.walk_without_access(self.site.callee(), at);
        let passings = self
            .site
            .arguments()
            .iter()
            .enumerate()
            .map(|(position, argument)| self.passing(position, argument))
            .collect();
        let values =
            ArgumentValues::new(self.site.arguments(), passings, rules.stored_references());
        let evaluated = values.evaluate(self.walk, called.end);
        let point = self.walk.builder().join(&[evaluated.end]);
        let passed = values.pass(evaluated.held, &mut self.walk.builder().lender(point));
        self.move_a_closure_called_once(point);
        (Walked::holding(point, called.held), passed)
    }

    fn passing(&self, position: usize, argument: &TypedArgument) -> &'static dyn Passing {
        if (self.next_pass.as_ref()).is_some_and(|pass| pass.keeps(position)) {
            return <dyn Passing>::kept(argument, self.walk.rules());
        }
        if self.leaves_out_a_closure(position, argument) {
            return &LeftOut;
        }
        let receiver = Receiver {
            parameter: self.site.parameter(position),
            target: ValueTarget::Operand(self.site.callee(), position),
        };
        <dyn Passing>::of(argument, &receiver, self.walk.rules())
    }

    fn leaves_out_a_closure(&self, position: usize, argument: &TypedArgument) -> bool {
        let rules = self.walk.rules();
        argument.borrow == Borrow::None
            && !matches!(argument.value.kind, TypedExprKind::Leaf(_))
            && (rules.borrow_holding_types()).can_keep_a_closure(&argument.value.ty)
            && (rules.value_uses().operands()).leaves_out(self.site.callee(), position)
    }

    fn move_a_closure_called_once(&mut self, point: PointId) {
        let callee = self.site.callee();
        let builder = self.walk.builder();
        if let Some(place) = LoanPlace::of(callee)
            && builder.closures().is_called_once(callee)
        {
            builder.lender(point).move_out(MovedPart {
                place,
                access: &Move,
                moving: Moving::Always,
                span: callee.span,
            });
        }
    }
}
