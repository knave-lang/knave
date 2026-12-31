use super::{TypeBinder, TypeExpr, TypeExprKind};

pub struct WhereBinders;

impl WhereBinders {
    pub fn of(type_expr: &TypeExpr) -> &[TypeBinder] {
        match type_expr.kind() {
            TypeExprKind::Where(binders, _) => binders,
            _ => &[],
        }
    }
}
