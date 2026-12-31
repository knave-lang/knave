use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::ownership::loan_slots::{AddedReference, FieldReads};
use crate::ownership::loans::scopes::value_results::ValueResults;
use crate::types::{
    Borrow, PassedCall, Type, TypedBinder, TypedControl, TypedExpr, TypedExprKind, TypedLeaf,
    TypedMatch, TypedPatternKind, TypedStructExpr,
};

pub struct BorrowedViews<'r> {
    fields: &'r FieldReads<'r>,
    borrowing: FxHashSet<BindingId>,
    holding_a_borrow: FxHashSet<BindingId>,
}

impl<'r> BorrowedViews<'r> {
    pub fn new(fields: &'r FieldReads<'r>) -> Self {
        Self {
            fields,
            borrowing: FxHashSet::default(),
            holding_a_borrow: FxHashSet::default(),
        }
    }

    pub fn add_name(&mut self, name: &TypedBinder, value: &TypedExpr) {
        if Self::is_a_borrowed_view(&name.ty) {
            self.add_halves_in(value);
            if (ValueResults::innermost(value).into_iter())
                .any(|result| self.are_borrowed_by(result))
            {
                self.borrowing.insert(name.binding);
            }
        } else if (name.ty.parts().into_iter()).any(Self::is_a_borrowed_view)
            && self.are_borrowed_in(value)
        {
            self.holding_a_borrow.insert(name.binding);
        }
    }

    fn add_halves_in(&mut self, value: &TypedExpr) {
        if let TypedExprKind::Control(TypedControl::Match(matched)) = &value.kind {
            self.add_halves_of(matched);
        }
        for result in ValueResults::of(value) {
            self.add_halves_in(result);
        }
    }

    pub fn add_halves_of(&mut self, matched: &TypedMatch) {
        if matched.value.ty.is_reference() || self.are_borrowed_in(&matched.value) {
            let binders = (matched.arms.iter())
                .filter(|arm| !matches!(arm.pattern.kind, TypedPatternKind::Bind(_)))
                .flat_map(|arm| arm.pattern.binders());
            (self.borrowing).extend(binders.map(|binder| binder.binding));
        }
    }

    pub fn are_borrowed_by(&self, value: &TypedExpr) -> bool {
        Self::is_a_borrowed_view(&value.ty)
            && match &value.kind {
                TypedExprKind::Leaf(TypedLeaf::Local(name)) => self.borrowing.contains(name),
                TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => {
                    self.fields.added_reference(value) == AddedReference::ToTheField
                        || self.are_borrowed_in(owner)
                }
                TypedExprKind::Borrow(_, lent) => !matches!(lent.kind, TypedExprKind::Leaf(_)),
                _ => Self::are_reached_by_a_call(value),
            }
    }

    fn is_a_borrowed_view(ty: &Type) -> bool {
        matches!(ty, Type::Ref(_, viewed) if viewed.is_held_as_view())
    }

    fn are_borrowed_in(&self, owner: &TypedExpr) -> bool {
        (ValueResults::innermost(owner).into_iter()).any(|result| match &result.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(name)) => self.holding_a_borrow.contains(name),
            TypedExprKind::Struct(TypedStructExpr::New(..))
            | TypedExprKind::Variant(..)
            | TypedExprKind::Call(..) => {
                (result.children().into_iter()).any(|part| self.are_borrowed_by(part))
            }
            _ => false,
        })
    }

    fn are_reached_by_a_call(value: &TypedExpr) -> bool {
        PassedCall::of(value).is_some_and(|call| {
            (call.arguments.iter()).any(|argument| {
                let passed = &argument.value;
                if argument.borrow == Borrow::Shared || passed.ty.is_reference() {
                    Self::are_parts_of(passed.ty.innermost_referent())
                } else {
                    Self::are_reached_by_a_call(passed)
                }
            })
        })
    }

    fn are_parts_of(ty: &Type) -> bool {
        (ty.parts().into_iter()).any(|part| part.is_held_as_view())
    }
}
