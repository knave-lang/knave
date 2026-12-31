use crate::types::body::RecurTarget;

pub(in crate::types) trait RecurTargets {
    fn recur_target(&self) -> RecurTarget;
}
