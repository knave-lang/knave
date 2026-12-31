use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::StructTable;

pub(in crate::emit) struct SharingStructs {
    structs: FxHashSet<BindingId>,
}

impl SharingStructs {
    pub(in crate::emit) fn among(structs: &StructTable) -> Self {
        let sharing = (structs.iter()).filter(|(_, structure)| structure.shares_a_parameter());
        Self {
            structs: sharing.map(|(binding, _)| binding).collect(),
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.structs.is_empty()
    }

    pub(super) fn contain(&self, structure: BindingId) -> bool {
        self.structs.contains(&structure)
    }
}
