use rustc_hash::FxHashSet;

use super::disputed_reads::DisputedReads;
use crate::core::BindingId;
use crate::types::fields::FieldReader;

pub(in crate::types) struct CopyingDefinitions {
    copying: FxHashSet<BindingId>,
    withheld: FxHashSet<BindingId>,
    disputed: DisputedReads,
}

impl CopyingDefinitions {
    pub(in crate::types::field_copies) fn new(
        copying: FxHashSet<BindingId>,
        withheld: FxHashSet<BindingId>,
        disputed: DisputedReads,
    ) -> Self {
        Self {
            copying,
            withheld,
            disputed,
        }
    }

    pub(in crate::types) fn copying(&self) -> &FxHashSet<BindingId> {
        &self.copying
    }

    pub(in crate::types) fn copies(&self, reader: &FieldReader) -> bool {
        self.copying.contains(&reader.binding)
    }

    pub(in crate::types) fn withholds(&self, reader: &FieldReader) -> bool {
        self.withheld.contains(&reader.binding)
    }

    pub(in crate::types) fn disputed(&self) -> &DisputedReads {
        &self.disputed
    }
}
