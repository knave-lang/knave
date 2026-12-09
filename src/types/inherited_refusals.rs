use rustc_hash::FxHashSet;

use super::pinning::InstantiationReport;
use super::written_refusal::WrittenRefusal;
use crate::core::BindingId;
use crate::diagnostic::Diagnostics;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct RefusedRead {
    pub(super) function: BindingId,
    pub(super) field_trait: BindingId,
    pub(super) refusal: WrittenRefusal,
}

#[derive(Default)]
pub(super) struct InheritedRefusals {
    sources: Vec<RefusedRead>,
    held: Vec<(RefusedRead, Diagnostics)>,
}

impl InheritedRefusals {
    pub(super) fn record_source(&mut self, refused: RefusedRead) {
        self.sources.push(refused);
    }

    pub(super) fn hold(&mut self, refused: RefusedRead, refusals: Diagnostics) {
        self.held.push((refused, refusals));
    }

    pub(super) fn admitted(self, report: &InstantiationReport) -> Diagnostics {
        let repeated = self.repeated(report);
        let mut admitted = Diagnostics::default();
        for (refused, refusals) in self.held {
            if !repeated.contains(&refused) {
                admitted.extend(refusals);
            }
        }
        admitted
    }

    fn repeated(&self, report: &InstantiationReport) -> FxHashSet<RefusedRead> {
        let mut repeated = FxHashSet::default();
        let mut pending = self.sources.clone();
        while let Some(refused) = pending.pop() {
            for caller in report.callers_of(refused.function) {
                let inherited = RefusedRead {
                    function: caller,
                    ..refused
                };
                if repeated.insert(inherited) {
                    pending.push(inherited);
                }
            }
        }
        repeated
    }
}
