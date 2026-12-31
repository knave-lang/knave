use crate::types::TypedExpr;

pub trait RetypeExpression {
    fn retype(&self, expr: &mut TypedExpr);
}
