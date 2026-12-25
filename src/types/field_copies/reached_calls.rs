use crate::core::BindingId;
use crate::types::pinning::{InstantiationReport, UnreachedFunctions};
use crate::types::reaching_reads::ReachingReads;
use crate::types::reaching_structs::ReachingStructs;
use crate::types::typed::TypedProgram;

pub(in crate::types) struct ReachedCalls<'r> {
    report: &'r InstantiationReport,
    program: &'r TypedProgram,
    unreached: UnreachedFunctions<'r>,
}

impl<'r> ReachedCalls<'r> {
    pub(in crate::types) fn new(
        report: &'r InstantiationReport,
        program: &'r TypedProgram,
        unreached: UnreachedFunctions<'r>,
    ) -> Self {
        Self {
            report,
            program,
            unreached,
        }
    }

    pub(super) fn all_reads(&self) -> ReachingReads<'_> {
        ReachingReads::new(self.report, self.program)
    }

    pub(super) fn structs(&self) -> ReachingStructs<'_> {
        ReachingStructs::new(self.report).leaving_out(&self.unreached)
    }

    pub(super) fn take_copies_of(&self, reader: BindingId) -> bool {
        self.program.ownership.field_copies.is_copied(reader)
    }

    pub(super) fn are_made_by(&self, caller: BindingId) -> bool {
        !self.unreached.include(caller)
    }
}
