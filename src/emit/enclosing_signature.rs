use rustc_hash::FxHashSet;

use crate::core::BindingId;

#[derive(Default)]
pub struct EnclosingSignature {
    pub lifetime: Option<String>,
    pub result_parameters: FxHashSet<BindingId>,
}
