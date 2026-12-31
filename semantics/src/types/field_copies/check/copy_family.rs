use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::diagnostic::Diagnostics;
use crate::types::field_copies::CopyKey;
use crate::types::obligations::ObligationQueue;
use crate::types::typed::TypedDefinition;

pub(in crate::types) struct CopyFamily {
    pub(in crate::types::field_copies) copies: Vec<(CopyKey, BindingId)>,
    pub(in crate::types::field_copies) checked: StartedCopies,
}

#[derive(Default)]
pub(in crate::types) struct StartedCopies {
    pub(in crate::types) typed: FxHashMap<BindingId, TypedDefinition>,
    pub(in crate::types) waiting: ObligationQueue,
    pub(in crate::types) problems: Diagnostics,
}
