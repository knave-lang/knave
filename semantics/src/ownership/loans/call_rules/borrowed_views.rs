use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::ownership::loan_slots::{AddedReference, FieldReads};
use crate::ownership::loans::scopes::value_results::ValueResults;
use crate::types::{
    Borrow, PassedCall, Type, TypedBinder, TypedExpr, TypedExprKind, TypedLeaf, TypedMatch,
    TypedPatternKind, TypedStructExpr,
};

pub struct BorrowedViews<'r> {
    fields: &'r FieldReads<'r>,
    names: FxHashSet<BindingId>,
}

impl<'r> BorrowedViews<'r> {
    pub fn new(fields: &'r FieldReads<'r>) -> Self {
        Self {
            fields,
            names: FxHashSet::default(),
        }
    }

    pub fn add_name(&mut self, name: &TypedBinder, value: &TypedExpr) {
        if self.are_reached_by(value) {
            self.names.insert(name.binding);
        }
    }

    pub fn add_names_of(&mut self, matched: &TypedMatch) {
        for arm in &matched.arms {
            if let TypedPatternKind::Bind(name) = &arm.pattern.kind {
                self.add_name(name, &matched.value);
            } else {
                self.add_halves(arm.pattern.binders(), &matched.value);
            }
        }
    }

    fn add_halves(&mut self, halves: Vec<&TypedBinder>, whole: &TypedExpr) {
        let hold_a_borrow = self.are_borrowed_in(whole);
        for half in halves {
            if hold_a_borrow || (whole.ty.is_reference() && Self::is_a_borrow_of_a_view(&half.ty)) {
                self.names.insert(half.binding);
            }
        }
    }

    fn are_reached_by(&self, value: &TypedExpr) -> bool {
        (ValueResults::innermost(value).into_iter()).any(|result| self.are_borrowed_by(result))
            || (!Self::is_a_borrowed_view(&value.ty) && self.are_borrowed_in(value))
    }

    pub fn are_borrowed_by(&self, value: &TypedExpr) -> bool {
        Self::is_a_borrowed_view(&value.ty)
            && match &value.kind {
                TypedExprKind::Leaf(TypedLeaf::Local(name)) => self.names.contains(name),
                TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => {
                    self.fields.added_reference(value) == AddedReference::ToTheField
                        || self.are_borrowed_in(owner)
                }
                TypedExprKind::Borrow(_, lent) if lent.ty.is_held_as_view() => {
                    !matches!(lent.kind, TypedExprKind::Leaf(_))
                }
                TypedExprKind::Borrow(_, lent) => self.are_reached_by(lent),
                _ => Self::are_reached_by_a_call(value),
            }
    }

    fn is_a_borrowed_view(ty: &Type) -> bool {
        ty.is_reference() && ty.innermost_referent().is_held_as_view()
    }

    fn is_a_borrow_of_a_view(ty: &Type) -> bool {
        matches!(ty, Type::Ref(_, viewed) if viewed.is_held_as_view())
    }

    fn are_borrowed_in(&self, owner: &TypedExpr) -> bool {
        (ValueResults::innermost(owner).into_iter()).any(|result| match &result.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(name)) => self.names.contains(name),
            TypedExprKind::Borrow(_, lent) => self.are_borrowed_in(lent),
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
