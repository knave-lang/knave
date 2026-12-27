use std::rc::Rc;

use super::ty::Type;
use super::type_slot::TypeSlot;
use super::typed::{TypedControl, TypedExpr, TypedExprKind};

pub(super) struct TypeSlots<'e> {
    expr: &'e mut TypedExpr,
}

impl<'e> TypeSlots<'e> {
    pub(super) fn of(expr: &'e mut TypedExpr) -> Self {
        Self { expr }
    }

    pub(super) fn visit(self, visit: &mut impl FnMut(TypeSlot, &mut Type)) {
        for binder in self.expr.binders_mut() {
            visit(TypeSlot::Binder(binder.span), &mut binder.ty);
        }
        if let TypedExprKind::Control(TypedControl::Match(matched)) = &mut self.expr.kind {
            for (span, ty) in
                (matched.arms.iter_mut()).flat_map(|arm| arm.pattern.literal_types_mut())
            {
                visit(TypeSlot::LiteralPattern(span), ty);
            }
        }
        visit(TypeSlot::Value, &mut self.expr.ty);
        if let TypedExprKind::Fn(lambda) = &mut self.expr.kind
            && let Some(wrapped) = &mut Rc::make_mut(lambda).wraps
        {
            visit(TypeSlot::WrappedFunction, &mut wrapped.ty);
        }
    }
}
