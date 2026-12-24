use super::type_parts::TypeParts;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedLambda, TypedStructExpr};

pub struct ReturnedHalf;

impl ReturnedHalf {
    pub fn may_reach_rustc_from(lambda: &TypedLambda) -> bool {
        match lambda.body.tail().map(|tail| &tail.ty) {
            Some(Type::Ref(_, inner)) => {
                inner.is_reference()
                    || (lambda.body.expressions()).any(Self::is_read_from_a_built_value_in)
            }
            _ => false,
        }
    }

    fn is_read_from_a_built_value_in(expr: &TypedExpr) -> bool {
        Self::is_read_from_a_built_value(expr)
            || (expr.children().into_iter()).any(Self::is_read_from_a_built_value_in)
    }

    fn is_read_from_a_built_value(expr: &TypedExpr) -> bool {
        matches!(
            &expr.kind,
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _))
                if TypeParts::exist_in(&owner.ty) && Self::borrows_in_place(owner)
        )
    }

    fn borrows_in_place(built: &TypedExpr) -> bool {
        matches!(built.kind, TypedExprKind::Borrow(..))
            || (built.children().into_iter()).any(Self::borrows_in_place)
    }
}
