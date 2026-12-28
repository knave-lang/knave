use super::body_builder::BodyBuilder;
use super::holdings::Holdings;
use super::loan_place::LoanPlace;
use super::point_id::PointId;
use crate::types::owners::TemporaryValue;
use crate::types::{TypedExpr, TypedExprKind, TypedStructExpr};

pub struct LentTemporary<'w> {
    value: &'w TypedExpr,
}

impl<'w> LentTemporary<'w> {
    pub fn behind(borrowed: &'w TypedExpr) -> Option<Self> {
        let value = LoanPlace::owner_at_the_root(borrowed);
        let is_owned = TemporaryValue::is_built_by(value) && Self::owns_along(borrowed);
        is_owned.then_some(Self { value })
    }

    pub fn lend(&self, builder: &mut BodyBuilder<'w>, point: PointId) -> Holdings {
        let loan = builder.lender(point).lend_temporary();
        builder.scopes().hold(self.value, loan);
        Holdings::from(loan)
    }

    fn owns_along(borrowed: &TypedExpr) -> bool {
        !borrowed.ty.is_reference()
            && !borrowed.ty.is_held_as_view()
            && match &borrowed.kind {
                TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => Self::owns_along(owner),
                _ => true,
            }
    }
}
