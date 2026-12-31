use rustc_hash::FxHashSet;

use super::refused_read::RefusedRead;
use crate::diagnostic::Diagnostics;
use crate::types::fields::ReachingStructs;
use crate::types::instantiation::InstantiationReport;

#[derive(Default)]
pub(in crate::types) struct InheritedRefusals {
    sources: Vec<RefusedRead>,
    held: Vec<(RefusedRead, Diagnostics)>,
}

impl InheritedRefusals {
    pub(in crate::types) fn record_source(&mut self, refused: RefusedRead) {
        self.sources.push(refused);
    }

    pub(in crate::types) fn hold(&mut self, refused: RefusedRead, refusals: Diagnostics) {
        self.held.push((refused, refusals));
    }

    pub(in crate::types) fn admitted(self, report: &InstantiationReport) -> Diagnostics {
        let mut admitted = Diagnostics::default();
        if self.held.is_empty() {
            return admitted;
        }
        let inherited = Self::inherited(&self.sources, report);
        for (refused, refusals) in self.held {
            if !inherited.contains(&refused) {
                admitted.extend(refusals);
            }
        }
        admitted
    }

    fn inherited(sources: &[RefusedRead], report: &InstantiationReport) -> FxHashSet<RefusedRead> {
        let passed_on = sources.iter().flat_map(|source| {
            let callers =
                ReachingStructs::new(report).passing_callers(source.function, source.owner);
            callers.into_iter().map(|(function, owner)| RefusedRead {
                function,
                owner,
                ..*source
            })
        });
        passed_on.collect()
    }
}
