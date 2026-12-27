use rustc_hash::FxHashMap;

use super::copy_key::CopyKey;
use crate::core::BindingId;
use crate::diagnostic::Diagnostics;
use crate::types::obligation_queue::ObligationQueue;
use crate::types::typed::TypedDefinition;

pub(in crate::types) struct CopyFamily {
    pub(super) copies: Vec<(CopyKey, BindingId)>,
    pub(super) checked: StartedCopies,
}

#[derive(Default)]
pub(in crate::types) struct StartedCopies {
    pub(in crate::types) typed: FxHashMap<BindingId, TypedDefinition>,
    pub(in crate::types) waiting: ObligationQueue,
    pub(in crate::types) problems: Diagnostics,
}
