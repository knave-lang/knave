mod argument_places;
mod kept_argument;
mod kept_value_report;
mod kept_value_reports;
mod storage_place;

pub use kept_value_reports::KeptValueReports;

use rustc_hash::FxHashMap;

use crate::diagnostic::Diagnostic;
use crate::types::{TypedExpr, TypedProgram};

use super::lent_temporary::ReachedValue;
use super::returned::ReportedLocalBorrows;
use argument_places::ArgumentPlaces;
use kept_value_report::KeptValueReport;
use kept_value_reports::LocalBorrowReport;
use storage_place::StoragePlace;

pub(super) struct KeptByArgument<'p> {
    pub(super) argument: &'p TypedExpr,
    pub(super) reached: ReachedValue<'p>,
    pub(super) diagnostic: Diagnostic,
}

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
        local_borrows: ReportedLocalBorrows<'p>,
        program: &'p TypedProgram,
    ) -> KeptValueReports {
        if self.found.is_empty() && local_borrows.is_empty() {
            return KeptValueReports::default();
        }
        let places = ArgumentPlaces::in_program(program);
        let reports = self.one_report_per_value(&local_borrows, &places);
        let local_borrows = (local_borrows.into_iter())
            .map(|borrow| LocalBorrowReport {
                place: places.storage(&borrow.dropped),
                diagnostic: borrow.diagnostic,
            })
            .collect();
        KeptValueReports::new(reports, local_borrows)
    }

    fn one_report_per_value(
        self,
        local_borrows: &ReportedLocalBorrows<'p>,
        places: &ArgumentPlaces,
    ) -> Vec<KeptValueReport> {
        let mut reports: Vec<KeptValueReport> = Vec::new();
        let mut positions: FxHashMap<*const TypedExpr, usize> = FxHashMap::default();
        for kept in self.found {
            let value = std::ptr::from_ref(kept.reached.value());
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

impl KeptByArgument<'_> {
    fn report(
        self,
        local_borrows: &ReportedLocalBorrows,
        places: &ArgumentPlaces,
    ) -> KeptValueReport {
        let holders = self.reached.holders();
        let value = places.temporary(self.reached.value());
        let views = (self.reached.views().iter()).map(|view| places.temporary(view));
        let is_local_borrow = local_borrows.name_the_place(self.argument);
        KeptValueReport {
            storage: (holders.first()).map_or(value, |local| StoragePlace::Local(*local)),
            places: (holders.iter())
                .map(|local| StoragePlace::Local(*local))
                .chain(views)
                .chain([value])
                .collect(),
            arguments: (places.innermost_around(self.argument).into_iter()).collect(),
            diagnostic: (!is_local_borrow).then_some(self.diagnostic),
        }
    }
}
