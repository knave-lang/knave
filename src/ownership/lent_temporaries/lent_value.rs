use crate::ownership::kept_temporary_problems::KeptValue;
use crate::types::TypedExpr;

pub struct LentValue<'e> {
    pub labeled: &'e TypedExpr,
    pub kept: &'e TypedExpr,
    pub kind: KeptValue,
}

impl<'e> LentValue<'e> {
    pub fn of(value: &'e TypedExpr, kind: KeptValue) -> Self {
        Self {
            labeled: value,
            kept: value,
            kind,
        }
    }
}
