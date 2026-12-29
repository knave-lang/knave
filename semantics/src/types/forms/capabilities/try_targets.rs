use crate::types::try_target::TryTarget;

pub(in crate::types) trait TryTargets {
    fn try_target(&self) -> TryTarget;
}
