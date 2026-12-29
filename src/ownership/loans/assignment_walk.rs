use super::argument_values::ArgumentValues;
use super::call_site::CallSite;
use super::call_walk::CallWalk;
use super::defined_local::{DefinedLocal, DefinitionKind};
use super::expression_walk::ExpressionWalk;
use super::fitted_passing::FittedPassing;
use super::lending::Lending;
use super::loan_kind::MutableLoan;
use super::loan_place::LoanPlace;
use super::losses::Received;
use super::outlived_borrows::OutlivedBorrows;
use super::passed_holdings::PassedHoldings;
use super::pending_loans::PendingLoans;
use super::point_id::PointId;
use super::taken_parameter::TakenParameter;
use crate::types::{PassedCall, TypedAssignment, TypedExpr, WholeWrite};

pub struct AssignmentWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
    assignment: &'w TypedAssignment,
    site: CallSite<'w>,
}

struct ReplacedLocal<'w> {
    local: &'w TypedExpr,
    place: LoanPlace,
}

impl<'w> ReplacedLocal<'w> {
    fn defined(&self) -> DefinedLocal<'w> {
        DefinedLocal {
            binding: self.place.root(),
            ty: &self.local.ty,
            kind: DefinitionKind::Replaced,
        }
    }
}

impl<'c, 'w> AssignmentWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>, assignment: &'w TypedAssignment) -> Self {
        Self {
            walk,
            assignment,
            site: CallSite::new(PassedCall {
                callee: &assignment.template,
                arguments: &assignment.arguments,
            }),
        }
    }

    pub fn walk(mut self, at: PointId) -> PointId {
        match self.replaced_local() {
            Some(replaced) => self.replaced(replaced, at),
            None => CallWalk::new(self.walk, self.site).passed(at).0.end,
        }
    }

    fn replaced_local(&mut self) -> Option<ReplacedLocal<'w>> {
        let local = WholeWrite::of(self.assignment)?.replaced_local()?;
        let place = LoanPlace::of(local)?;
        let is_owned = (self.walk.builder().locals().owned()).include(place.root());
        is_owned.then_some(ReplacedLocal { local, place })
    }

    fn replaced(mut self, replaced: ReplacedLocal<'w>, at: PointId) -> PointId {
        let local = replaced.defined();
        let (point, passed) = self.passed_to(replaced, at);
        for passed in passed {
            self.define(point, local, passed);
        }
        point
    }

    fn passed_to(
        &mut self,
        replaced: ReplacedLocal<'w>,
        at: PointId,
    ) -> (PointId, Vec<PassedHoldings>) {
        let value = self.value();
        self.pending_loans().open_replacement();
        let evaluated = value.evaluate(self.walk, at);
        let point = self.overwritten(replaced, evaluated.end);
        let passed = value.pass(evaluated.operands, (self.walk.builder(), point));
        self.pending_loans().close_replacement();
        (point, passed)
    }

    fn pending_loans(&mut self) -> &mut PendingLoans {
        self.walk.builder().locals().pending().loans_mut()
    }

    fn overwritten(&mut self, replaced: ReplacedLocal<'w>, at: PointId) -> PointId {
        let dropped = self.dropped(replaced.local, at);
        let point = self.walk.builder().join(&[dropped]);
        (self.walk.builder().lender(point)).lend(Lending::new(
            replaced.place,
            &MutableLoan,
            replaced.local.span,
        ));
        point
    }

    fn define(&mut self, point: PointId, local: DefinedLocal<'w>, passed: PassedHoldings) {
        self.receive(point, &passed);
        let held = OutlivedBorrows::new(self.walk.rules()).kept_as(local.ty, passed.all());
        self.walk.builder().define(point, local, &held);
    }

    fn value(&self) -> ArgumentValues<'w> {
        let rules = self.walk.rules();
        let position = self.assignment.value_position();
        let value = self.assignment.value();
        let parameter = TakenParameter::of_call(&self.site, position, rules);
        ArgumentValues::new(vec![FittedPassing::new(value, &parameter, rules)])
    }

    fn dropped(&mut self, local: &'w TypedExpr, at: PointId) -> PointId {
        if self.walk.rules().owned_types().drop_plainly(&local.ty) {
            at
        } else {
            self.walk.expr(local, at).end
        }
    }

    fn receive(&mut self, point: PointId, passed: &PassedHoldings) {
        if passed.hold_a_lost_borrow() {
            self.walk.builder().losses().received.push(Received {
                callee: &self.assignment.template,
                point,
                held: passed.received().into_owned(),
            });
        }
    }
}
