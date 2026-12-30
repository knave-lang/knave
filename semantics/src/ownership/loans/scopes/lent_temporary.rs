use crate::ownership::loans::body_builder::BodyBuilder;
use crate::ownership::loans::holdings::Holdings;
use crate::ownership::loans::loan_place::LoanPlace;
use crate::ownership::loans::point_id::PointId;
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

    pub fn named(value: &'w TypedExpr) -> Self {
        Self { value }
    }

    pub fn owning(part: &'w TypedExpr) -> Option<Self> {
        match &part.kind {
            TypedExprKind::Borrow(_, value) => Self::owning(value),
            _ if part.ty.is_reference() => None,
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => Self::owning(owner),
            _ => TemporaryValue::is_built_by(part).then_some(Self { value: part }),
        }
    }

    pub fn lend(&self, builder: &mut BodyBuilder<'w>, point: PointId) -> Holdings {
        let loan = builder.lender(point).lend_temporary();
        builder.scopes().hold(self.value, loan);
        Holdings::from(loan)
    }

    fn owns_along(borrowed: &TypedExpr) -> bool {
        !borrowed.ty.is_reference()
            && match &borrowed.kind {
                TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => Self::owns_along(owner),
                _ => true,
            }
    }
}
