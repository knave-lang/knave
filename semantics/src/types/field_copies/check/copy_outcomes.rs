use super::checked_readers::CheckedReaders;
use super::copy_failure::CopyFailure;
use super::copy_families::CopyFamilies;
use crate::diagnostic::Diagnostics;
use crate::types::field_copies::{CopyKey, CopyPlan};
use crate::types::program::DefinitionGraph;

pub(in crate::types::field_copies) struct CopyOutcomes<'g> {
    families: CopyFamilies<'g>,
    readers: CheckedReaders<'g>,
    failed: Vec<CopyKey>,
    failures: Vec<CopyFailure<'g>>,
}

impl<'g> CopyOutcomes<'g> {
    pub(in crate::types::field_copies) fn new(
        plan: &'g CopyPlan,
        graph: &'g DefinitionGraph<'g>,
    ) -> Self {
        Self {
            families: CopyFamilies::new(plan),
            readers: CheckedReaders::new(plan, graph),
            failed: Vec::new(),
            failures: Vec::new(),
        }
    }

    pub(in crate::types::field_copies) fn finish_family(
        &mut self,
        family: &[CopyKey],
        problems: &Diagnostics,
    ) {
        if self.is_blocked(family) {
            self.failed.extend_from_slice(family);
        } else if !problems.is_empty() {
            self.failed.extend_from_slice(family);
            self.record_failures(family, problems);
        }
    }

    pub(in crate::types::field_copies) fn has_failed(&self, family: &[CopyKey]) -> bool {
        family.iter().any(|copy| self.failed.contains(copy))
    }

    pub(in crate::types::field_copies) fn into_failures(self) -> Vec<CopyFailure<'g>> {
        self.failures
    }

    fn is_blocked(&self, family: &[CopyKey]) -> bool {
        (self.failed.iter()).any(|failed| self.families.calls(family, failed))
    }

    fn record_failures(&mut self, family: &[CopyKey], problems: &Diagnostics) {
        let failures =
            (problems.into_iter()).map(|problem| self.readers.failure(family, problem.clone()));
        self.failures.extend(failures);
    }
}
