use super::copied_read::CopiedRead;
use super::copy_key::CopyKey;
use super::starting_type::StartingType;
use crate::source::Span;
use crate::types::ty::Type;

#[derive(Clone)]
pub(in crate::types) struct PlannedCopy {
    pub(super) key: CopyKey,
    pub(super) starting: StartingType,
    pub(super) reads: Vec<CopiedRead>,
}

impl PlannedCopy {
    pub(in crate::types) fn starting_type(&self, fresh: impl FnMut() -> Type) -> Type {
        self.starting.opened(fresh)
    }

    pub(super) fn is_pinned(&self) -> bool {
        self.starting.is_pinned()
    }

    pub(super) fn read_at(&self, label: Span) -> Option<&CopiedRead> {
        self.owner_reads().find(|read| read.span == label)
    }

    fn owner_reads(&self) -> impl Iterator<Item = &CopiedRead> {
        (self.reads.iter()).filter(|read| self.key.owners.contains(&read.owner))
    }
}
