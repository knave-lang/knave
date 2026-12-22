use crate::core::FieldLabel;
use crate::source::Span;
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedStructExpr};

pub(in crate::types) struct FieldReadExpr {
    value: TypedExpr,
    label: FieldLabel,
}

impl FieldReadExpr {
    pub(in crate::types) fn new(value: TypedExpr, label: &FieldLabel) -> Self {
        Self {
            value,
            label: label.clone(),
        }
    }

    pub(in crate::types) fn typed(self, ty: Type, span: Span) -> TypedExpr {
        let kind = TypedExprKind::Struct(TypedStructExpr::Field(Box::new(self.value), self.label));
        TypedExpr { kind, ty, span }
    }
}
