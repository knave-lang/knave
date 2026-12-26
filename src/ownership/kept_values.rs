mod argument_places;
mod kept_argument;
#[cfg(test)]
mod kept_argument_fixture;
mod kept_by_argument;
mod kept_value_error;
mod kept_value_report;
mod kept_value_reports;
mod local_borrow_across_runs;
mod reached_storage;
mod storage_place;

pub use kept_by_argument::KeptByArgument;
pub use kept_value_reports::KeptValueReports;

use rustc_hash::FxHashMap;

use crate::types::{TypedExpr, TypedProgram};

use super::returned::LocalBorrowsInRun;
use argument_places::ArgumentPlaces;
use kept_value_report::KeptValueReport;
use local_borrow_across_runs::LocalBorrowAcrossRuns;

#[derive(Default)]
pub(super) struct KeptValues<'p> {
    found: Vec<KeptByArgument<'p>>,
}

impl<'p> KeptValues<'p> {
    pub(super) fn extend(&mut self, found: Vec<KeptByArgument<'p>>) {
        self.found.extend(found);
    }

    pub(super) fn reports_beside(
        self,
        local_borrows: LocalBorrowsInRun<'p>,
        program: &'p TypedProgram,
    ) -> KeptValueReports {
        if self.found.is_empty() && local_borrows.is_empty() {
            return KeptValueReports::default();
        }
        let places = ArgumentPlaces::in_program(program);
        let reports = self.one_report_per_value(&local_borrows, &places);
        let local_borrows = (local_borrows.into_iter())
            .map(|borrow| {
                LocalBorrowAcrossRuns::new(places.storage(&borrow.dropped), borrow.diagnostic)
            })
            .collect();
        KeptValueReports::new(reports, local_borrows)
    }

    fn one_report_per_value(
        self,
        local_borrows: &LocalBorrowsInRun<'p>,
        places: &ArgumentPlaces,
    ) -> Vec<KeptValueReport> {
        let mut reports: Vec<KeptValueReport> = Vec::new();
        let mut positions: FxHashMap<*const TypedExpr, usize> = FxHashMap::default();
        for kept in self.found {
            let value = std::ptr::from_ref(kept.value());
            let report = kept.report(local_borrows, places);
            match positions.get(&value) {
                Some(position) => reports[*position].join(report),
                None => {
                    positions.insert(value, reports.len());
                    reports.push(report);
                }
            }
        }
        reports
    }
}
