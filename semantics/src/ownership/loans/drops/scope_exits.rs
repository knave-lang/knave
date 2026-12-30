use super::value_drops::ValueDrops;
use crate::ownership::loans::arm_exits::ArmExits;

#[derive(Default)]
pub struct ScopeExits<'w> {
    pub arms: ArmExits<'w>,
    pub drops: ValueDrops,
}
