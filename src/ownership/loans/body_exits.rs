use super::arm_exit::ArmExit;
use super::holdings::Holdings;

#[derive(Default)]
pub struct BodyExits<'w> {
    pub returned: Holdings,
    pub arms: Vec<ArmExit<'w>>,
}
