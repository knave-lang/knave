use crate::scope::Scope;
use crate::types::typed::{TypedBinder, TypedExpr, TypedExprKind};

#[derive(Clone, Copy, Default)]
pub(in crate::types) struct PassingWriter {
    expansion: Option<Scope>,
}

impl PassingWriter {
    pub(in crate::types) fn within(self, expr: &TypedExpr) -> Self {
        match &expr.kind {
            TypedExprKind::Call(_, arguments) => Self {
                expansion: arguments.passing_expansion(self.expansion),
            },
            _ => self,
        }
    }

    pub(in crate::types) fn of_value_bound_to(binder: &TypedBinder) -> Self {
        Self {
            expansion: binder.bound_by,
        }
    }

    pub(in crate::types) fn expansion(self) -> Option<Scope> {
        self.expansion
    }
}
