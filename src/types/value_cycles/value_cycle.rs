use super::ValueUse;
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::types::collection_capabilities::DeclaredNames;
use crate::types::problems::ValueCycleProblems;

pub(super) struct ValueCycle {
    reads: Vec<ValueUse>,
}

impl ValueCycle {
    pub(super) fn new(reads: Vec<ValueUse>) -> Self {
        Self { reads }
    }

    pub(super) fn members(&self) -> impl Iterator<Item = BindingId> + '_ {
        self.reads.iter().map(|read| read.user)
    }

    pub(super) fn problem(&self, names: &impl DeclaredNames) -> Diagnostic {
        let name = |binding| names.declared_name(binding);
        match self.reads.as_slice() {
            [only] => ValueCycleProblems::reads_itself(&name(only.user), only.span),
            reads => ValueCycleProblems::read_each_other(
                &name(reads[0].user),
                reads.iter().map(|read| {
                    ValueCycleProblems::read(&name(read.user), &name(read.used), read.span)
                }),
            ),
        }
    }
}
