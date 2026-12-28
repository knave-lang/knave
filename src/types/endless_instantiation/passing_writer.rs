use super::{NeedSite, SitedExpr};
use crate::scope::Scope;
use crate::types::typed::{TypedBinder, TypedExpr, TypedExprKind};

#[derive(Clone, Copy, Default)]
pub(super) struct PassingWriter {
    expansion: Option<Scope>,
}

impl PassingWriter {
    pub(super) fn enter_call(&mut self, call: &TypedExpr) -> Self {
        let expansion = match &call.kind {
            TypedExprKind::Call(_, arguments) => arguments.passing_expansion(self.expansion),
            _ => self.expansion,
        };
        self.enter(expansion)
    }

    pub(super) fn enter_binding(&mut self, binder: &TypedBinder) -> Self {
        self.enter(binder.bound_by)
    }

    fn enter(&mut self, expansion: Option<Scope>) -> Self {
        std::mem::replace(self, Self { expansion })
    }

    pub(super) fn site<'e>(&self, expr: &'e TypedExpr) -> SitedExpr<'e> {
        SitedExpr {
            expr,
            site: NeedSite {
                call: expr.span,
                passing_expansion: self.expansion,
            },
        }
    }
}
