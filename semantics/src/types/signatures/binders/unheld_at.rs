use super::unheld_binder::UnheldBinder;

pub(in crate::types) struct UnheldAt {
    pub(in crate::types) holder_position: usize,
    pub(in crate::types) binder_position: usize,
    pub(in crate::types) holder_held: bool,
    pub(in crate::types) binder: UnheldBinder,
}
