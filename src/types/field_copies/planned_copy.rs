use super::copied_read::CopiedRead;
use super::copy_key::CopyKey;
use crate::source::Span;
use crate::types::ty::Type;

pub(in crate::types) struct PlannedCopy {
    pub(in crate::types) key: CopyKey,
    pub(in crate::types) pinned: Type,
    pub(in crate::types) infers_result: bool,
    pub(in crate::types) reads: Vec<CopiedRead>,
}

impl PlannedCopy {
    pub(in crate::types) fn with_inferred_result(&self, fresh: impl FnOnce() -> Type) -> Type {
        match &self.pinned {
            Type::Function(kind, parameters, _) if self.infers_result => {
                Type::Function(*kind, parameters.clone(), Box::new(fresh()))
            }
            pinned => pinned.clone(),
        }
    }

    pub(super) fn is_pinned(&self) -> bool {
        self.pinned.is_concrete()
    }

    pub(super) fn read_within(&self, problem: Span) -> Option<&CopiedRead> {
        let mut within = self
            .owner_reads()
            .filter(|read| problem.contains(read.span));
        within.next().or_else(|| self.owner_reads().next())
    }

    fn owner_reads(&self) -> impl Iterator<Item = &CopiedRead> {
        (self.reads.iter()).filter(|read| self.key.owners.contains(&read.owner))
    }
}
