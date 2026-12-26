use super::reached_value::ReachedValue;
use crate::ownership::kept_temporary_problems::KeptValue;
use crate::types::TypedExpr;

pub struct LentValue<'e> {
    pub labeled: &'e TypedExpr,
    pub reached: ReachedValue<'e>,
    pub kind: KeptValue,
}

impl<'e> LentValue<'e> {
    pub(super) fn of(reached: ReachedValue<'e>, kind: KeptValue) -> Self {
        Self {
            labeled: reached.value(),
            reached,
            kind,
        }
    }
}
