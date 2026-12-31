use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;

#[derive(Default)]
pub struct ClosureForms {
    pub lending: FxHashSet<BindingId>,
    pub tied: FxHashSet<BindingId>,
    pub refused: FxHashSet<BindingId>,
    pub refusing_definitions: FxHashSet<BindingId>,
    pub elided_parameters: FxHashSet<BindingId>,
    pub lent_positions: FxHashMap<BindingId, Vec<usize>>,
    pub one_lifetime_positions: FxHashMap<BindingId, Vec<usize>>,
}
