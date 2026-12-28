use super::lenders::Lenders;
use super::reached_value::ReachedValue;
use crate::ownership::bound_locals::BoundLocals;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct LocalOwners<'w, 'b, 'p, 'e> {
    pub lenders: &'w Lenders<'p>,
    pub bound: &'w BoundLocals<'b, 'p, 'e>,
    pub argument_locals: &'w BoundLocals<'b, 'p, 'e>,
}

impl<'e> LocalOwners<'_, '_, '_, 'e> {
    pub(super) fn owner_of(&self, value: &'e TypedExpr) -> Option<ReachedValue<'e>> {
        self.initializer(value).or_else(|| self.binder(value))
    }

    fn initializer(&self, value: &'e TypedExpr) -> Option<ReachedValue<'e>> {
        self.bound
            .owner(value)
            .filter(|initializer| self.holds_own_value(initializer))
            .map(|initializer| ReachedValue::of(initializer).bound_to(value, initializer))
    }

    fn binder(&self, binder: &'e TypedExpr) -> Option<ReachedValue<'e>> {
        let taken = self.bound.taken_by_binder(binder)?;
        let owns = self.argument_locals.taken_by_binder(binder).is_none()
            && !Self::may_be_a_borrow(&binder.ty)
            && !self.lenders.program.type_holds_borrow(&binder.ty)
            && self.holds_own_value(taken);
        owns.then(|| ReachedValue::of(binder))
    }

    fn holds_own_value(&self, initializer: &TypedExpr) -> bool {
        if Self::may_be_a_borrow(&initializer.ty) {
            return false;
        }
        match initializer.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                !self.lenders.borrow_parameter(binding)
            }
            _ => true,
        }
    }

    fn may_be_a_borrow(ty: &Type) -> bool {
        ty.is_reference() || matches!(ty, Type::Generic(_))
    }
}
