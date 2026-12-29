use super::arm_exits::ArmExits;
use super::value_drops::ValueDrops;

#[derive(Default)]
pub struct ScopeExits<'w> {
    pub arms: ArmExits<'w>,
    pub drops: ValueDrops,
}
