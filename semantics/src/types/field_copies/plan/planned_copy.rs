use super::copied_read::CopiedRead;
use super::starting_type::StartingType;
use crate::source::Span;
use crate::types::field_copies::CopyKey;
use crate::types::ty::Type;

#[derive(Clone)]
pub(in crate::types) struct PlannedCopy {
    key: CopyKey,
    starting: StartingType,
    reads: Vec<CopiedRead>,
}

impl PlannedCopy {
    pub(in crate::types::field_copies) fn new(
        key: CopyKey,
        starting: StartingType,
        reads: Vec<CopiedRead>,
    ) -> Self {
        Self {
            key,
            starting,
            reads,
        }
    }

    pub(in crate::types::field_copies) fn key(&self) -> &CopyKey {
        &self.key
    }

    pub(in crate::types) fn starting_type(&self, fresh: impl FnMut() -> Type) -> Type {
        self.starting.opened(fresh)
    }

    pub(in crate::types::field_copies) fn read_at(&self, label: Span) -> Option<&CopiedRead> {
        self.owner_reads().find(|read| read.span == label)
    }

    fn owner_reads(&self) -> impl Iterator<Item = &CopiedRead> {
        (self.reads.iter()).filter(|read| self.key.owners().contains(&read.owner))
    }
}
