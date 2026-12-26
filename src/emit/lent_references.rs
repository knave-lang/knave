use rustc_hash::FxHashSet;

use super::generic_callees::GenericCallees;
use super::type_origins::TypeOrigins;
use crate::core::BindingId;
use crate::types::{PassedCall, Type, TypedExpr, TypedExprKind, TypedLeaf, TypedStructExpr};

pub(super) struct LentReferences<'a> {
    callees: &'a GenericCallees<'a>,
    locals: FxHashSet<BindingId>,
}

impl<'a> LentReferences<'a> {
    pub(super) fn new(callees: &'a GenericCallees<'a>) -> Self {
        Self {
            callees,
            locals: FxHashSet::default(),
        }
    }

    pub(super) fn bind(&mut self, local: BindingId, value: &TypedExpr) {
        if self.contain(value) {
            self.locals.insert(local);
        }
    }

    pub(super) fn contain(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => self.locals.contains(local),
            TypedExprKind::Borrow(..) | TypedExprKind::Struct(TypedStructExpr::Field(..)) => {
                matches!(&value.ty, Type::Ref(_, lent) | Type::Mut(_, lent) if !lent.is_reference())
            }
            TypedExprKind::Control(_) => {
                let tails = TypeOrigins::new(self.callees).of(value);
                tails.into_iter().all(|tail| self.contain(tail))
            }
            _ => PassedCall::of(value).is_some_and(|call| self.are_lent_by(call.callee)),
        }
    }

    fn are_lent_by(&self, callee: &TypedExpr) -> bool {
        let TypedExprKind::Leaf(TypedLeaf::Global(function, _)) = callee.kind else {
            return false;
        };
        (self.callees.plan().definition(function)).is_some_and(|definition| {
            matches!(&definition.scheme.body, Type::Function(_, _, result) if result.is_reference())
        })
    }
}
