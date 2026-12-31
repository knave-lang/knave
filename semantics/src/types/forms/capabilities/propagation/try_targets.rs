use crate::types::forms::TryTarget;

pub(in crate::types) trait TryTargets {
    fn try_target(&self) -> TryTarget;
}
