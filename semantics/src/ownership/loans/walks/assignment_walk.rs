use super::assignment_drop::AssignmentDrop;
use crate::ownership::loans::argument_values::ArgumentValues;
use crate::ownership::loans::call_site::CallSite;
use crate::ownership::loans::call_walk::CallWalk;
use crate::ownership::loans::expression_walk::ExpressionWalk;
use crate::ownership::loans::fitted_passing::FittedPassing;
use crate::ownership::loans::held_value::HeldValue;
use crate::ownership::loans::holdings::Holdings;
use crate::ownership::loans::lending::Lending;
use crate::ownership::loans::loan_kind::MutableLoan;
use crate::ownership::loans::loan_place::LoanPlace;
use crate::ownership::loans::locals::{DefinedLocal, DefinitionKind};
use crate::ownership::loans::outlived_borrows::OutlivedBorrows;
use crate::ownership::loans::passed_holdings::PassedHoldings;
use crate::ownership::loans::pending::PendingLoans;
use crate::ownership::loans::point_id::PointId;
use crate::ownership::loans::taken_parameter::TakenParameter;
use crate::ownership::loans::value_use::ValueUse;

use crate::core::BindingId;
use crate::types::{PassedCall, TypedAssignment, TypedExpr, WholeWrite};

pub struct AssignmentWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
    assignment: &'w TypedAssignment,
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
        Self { walk, assignment }
    }

    pub fn walk(mut self, at: PointId) -> PointId {
        let (assigned, written) = match self.replaced_local() {
            Some(replaced) => self.replaced(replaced, at),
            None => self.called(at),
        };
        AssignmentDrop::new(self.walk, self.assignment).after(assigned, written)
    }

    fn called(&mut self, at: PointId) -> (PointId, Holdings) {
        let site = self.site();
        let (called, passed) = CallWalk::new(self.walk, site).passed(at);
        let written = passed[self.assignment.value_position()].received();
        (called.end, written.into_owned())
    }

    fn replaced_local(&mut self) -> Option<ReplacedLocal<'w>> {
        let local = WholeWrite::of(self.assignment)?.replaced_local()?;
        let place = LoanPlace::of(local)?;
        let is_owned = (self.walk.builder().locals().owned()).include(place.root());
        is_owned.then_some(ReplacedLocal { local, place })
    }

    fn replaced(&mut self, replaced: ReplacedLocal<'w>, at: PointId) -> (PointId, Holdings) {
        let local = replaced.defined();
        let (point, passed) = self.passed_to(replaced, at);
        let losses = self.walk.builder().losses();
        losses.receive((&self.assignment.template, point), &passed);
        let written = Holdings::from(passed.as_slice());
        for passed in passed {
            self.define(point, local, passed);
        }
        (point, written)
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
        let owned = self.walk.rules().owned_types();
        let passed = value.pass(evaluated.operands, (self.walk.builder(), point), owned);
        self.pending_loans().close_replacement();
        (point, passed)
    }

    fn pending_loans(&mut self) -> &mut PendingLoans {
        self.walk.builder().locals().pending().loans_mut()
    }

    fn overwritten(&mut self, replaced: ReplacedLocal<'w>, at: PointId) -> PointId {
        let dropped = self.dropped((replaced.place.root(), replaced.local), at);
        let point = self.walk.builder().join(&[dropped]);
        (self.walk.builder().lender(point)).lend(Lending::new(
            replaced.place,
            &MutableLoan,
            replaced.local.span,
        ));
        point
    }

    fn define(&mut self, point: PointId, local: DefinedLocal<'w>, passed: PassedHoldings) {
        let held = OutlivedBorrows::new(self.walk.rules()).kept_as(local.ty, passed.all());
        self.walk.builder().define(point, local, &held);
    }

    fn value(&self) -> ArgumentValues<'w> {
        let rules = self.walk.rules();
        let position = self.assignment.value_position();
        let value = self.assignment.value();
        let site = self.site();
        let parameter = TakenParameter::of_call(&site, position, rules);
        ArgumentValues::new(vec![FittedPassing::new(value, &parameter, rules)])
    }

    fn dropped(&mut self, (root, local): (BindingId, &'w TypedExpr), at: PointId) -> PointId {
        if self.walk.rules().owned_types().drop_plainly(&local.ty) {
            return at;
        }
        let point = self.walk.builder().join(&[at]);
        let old = HeldValue::of(root);
        let dropped = ValueUse::dropped(old, local.span);
        self.walk.builder().lender(point).use_value(dropped);
        point
    }

    fn site(&self) -> CallSite<'w> {
        CallSite::new(PassedCall {
            callee: &self.assignment.template,
            arguments: &self.assignment.arguments,
        })
    }
}
