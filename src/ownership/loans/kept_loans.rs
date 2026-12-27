use rustc_hash::FxHashMap;

use super::holdings::Holdings;
use super::loan_depth::LoanDepth;
use super::loan_id::LoanId;
use super::point_id::PointId;
use crate::core::BindingId;
use crate::types::{TypedAssignment, TypedExpr, TypedExprKind, WholeWrite};

#[derive(Default)]
pub struct KeptLoans {
    by_owner: Vec<(BindingId, LoanId)>,
    replaced_at: FxHashMap<BindingId, Vec<PointId>>,
}

impl KeptLoans {
    pub fn keep(&mut self, argument: &TypedExpr, passed: &Holdings) {
        let Some(owner) = Self::lent_place(argument).place_root() else {
            return;
        };
        let outermost = passed.loans().filter(|(depth, _)| *depth == LoanDepth::TOP);
        self.by_owner
            .extend(outermost.map(|(_, loan)| (owner, loan)));
    }

    fn lent_place(argument: &TypedExpr) -> &TypedExpr {
        match &argument.kind {
            TypedExprKind::Borrow(_, place) => place,
            _ => argument,
        }
    }

    pub fn end_at(&mut self, assignment: &TypedAssignment, point: PointId) {
        if let Some(replaced) = WholeWrite::of(assignment).and_then(|write| write.local()) {
            self.replaced_at.entry(replaced).or_default().push(point);
        }
    }

    pub fn by_owner(&self) -> impl Iterator<Item = (BindingId, LoanId)> + '_ {
        self.by_owner.iter().copied()
    }

    pub fn end_for(&self, owner: BindingId, point: PointId) -> bool {
        (self.replaced_at.get(&owner)).is_some_and(|points| points.contains(&point))
    }
}
