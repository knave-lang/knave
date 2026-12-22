use rustc_hash::FxHashSet;

use crate::core::BindingId;

pub(in crate::types) struct CopyingDefinitions {
    pub(in crate::types) copying: FxHashSet<BindingId>,
    pub(in crate::types) blocked: FxHashSet<BindingId>,
}
