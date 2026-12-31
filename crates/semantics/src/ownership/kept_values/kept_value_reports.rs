use super::kept_value_report::KeptValueReport;
use super::local_borrow_across_runs::LocalBorrowAcrossRuns;
use super::storage_place::StoragePlace;
use crate::diagnostic::{Diagnostic, Diagnostics, HelpReplacement};

#[derive(Debug, Default)]
pub struct KeptValueReports {
    reports: Vec<KeptValueReport>,
    local_borrows: Vec<LocalBorrowAcrossRuns>,
}

impl KeptValueReports {
    pub(super) fn new(
        reports: Vec<KeptValueReport>,
        local_borrows: Vec<LocalBorrowAcrossRuns>,
    ) -> Self {
        Self {
            reports,
            local_borrows,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.reports.is_empty()
    }

    pub fn retaining_local_borrows(mut self, stands: impl Fn(&Diagnostic) -> bool) -> Self {
        (self.local_borrows).retain(|borrow| stands(borrow.diagnostic()));
        self
    }

    pub fn without_local_borrows(mut self) -> Self {
        self.local_borrows.clear();
        self
    }

    pub fn followed_by(mut self, later: Self) -> Self {
        self.reports
            .retain(|report| report.printed_error().is_some());
        self.reports.extend(later.reports);
        self.local_borrows.extend(later.local_borrows);
        self
    }

    pub fn joined_to(self, found: Diagnostics) -> Diagnostics {
        let mut joined = found.map(|diagnostic| self.with_replaced_helps(diagnostic));
        let shown = self.shown();
        joined.retain(|diagnostic| !shown.iter().any(|report| report.covers(diagnostic)));
        let kept_values: Diagnostics = (shown.iter())
            .filter_map(KeptValueReport::printed_error)
            .cloned()
            .collect();
        joined.extend(kept_values.distinct());
        joined
    }

    fn with_replaced_helps(&self, diagnostic: Diagnostic) -> Diagnostic {
        let printed = (self.local_borrows.iter()).filter(|borrow| borrow.prints_as(&diagnostic));
        let borrowed = self.storages_reached_through(printed);
        let replaced = (self.reports.iter())
            .filter(|report| report.is_stored_in_one_of(&borrowed))
            .filter_map(KeptValueReport::printed_error);
        HelpReplacement::of_each_different(replaced.flat_map(Diagnostic::helps))
            .applied_to(diagnostic)
    }

    fn shown(self) -> Vec<KeptValueReport> {
        let borrowed = self.storages_reached_through(self.local_borrows.iter());
        let mut shown: Vec<KeptValueReport> = Vec::new();
        for report in self.reports {
            let repeats = (shown.iter()).any(|earlier| report.shares_an_argument_with(earlier));
            if !repeats && !report.is_stored_in_one_of(&borrowed) {
                shown.push(report);
            }
        }
        shown
    }

    fn storages_reached_through<'b>(
        &self,
        borrows: impl Iterator<Item = &'b LocalBorrowAcrossRuns>,
    ) -> Vec<StoragePlace> {
        borrows
            .flat_map(|borrow| {
                (self.reports.iter())
                    .filter_map(|report| report.storage_reached_through(borrow.place()))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::kept_argument::KeptArgument;
    use super::super::kept_argument_fixture::KeptArgumentFixture;
    use super::super::kept_value_error::KeptValueError;
    use super::super::reached_storage::ReachedStorage;
    use super::{KeptValueReport, KeptValueReports, LocalBorrowAcrossRuns, StoragePlace};
    use crate::core::BindingId;
    use crate::diagnostic::{Diagnostic, DiagnosticCode, Diagnostics, Label};
    use crate::source::{SourceId, Span};

    struct ReportsFixture;

    impl ReportsFixture {
        fn local(index: u32) -> StoragePlace {
            StoragePlace::Local(BindingId::from_index(index))
        }

        fn kept(title: &str, local: u32, argument: KeptArgument) -> KeptValueReports {
            let storage = ReachedStorage::new(Self::local(local), [Self::local(local)]);
            Self::one(storage, argument, Self::printed(title))
        }

        fn one(
            storage: ReachedStorage,
            argument: KeptArgument,
            error: KeptValueError,
        ) -> KeptValueReports {
            let report = KeptValueReport::new(storage, Some(argument), error);
            KeptValueReports::new(vec![report], Vec::new())
        }

        fn printed(title: &str) -> KeptValueError {
            KeptValueError::Printed(
                Self::error(DiagnosticCode::KEPT_TEMPORARY_ARGUMENT, title, 0)
                    .with_help(format!("help of {title}")),
            )
        }

        fn kept_by(call: u8, title: &str) -> KeptValueReports {
            Self::kept(
                title,
                call.into(),
                KeptArgumentFixture::of_call(call.into()),
            )
        }

        fn local_borrow_kept_by(call: u8) -> KeptValueReports {
            let storage = Self::local(call.into());
            Self::one(
                ReachedStorage::new(storage, [storage]),
                KeptArgumentFixture::of_call(call.into()),
                KeptValueError::LeftToLocalBorrow,
            )
        }

        fn kept_through(view: u32, title: &str) -> KeptValueReports {
            let storage = ReachedStorage::new(Self::local(0), [Self::local(0), Self::local(view)]);
            let argument = KeptArgumentFixture::of_call(0);
            Self::one(storage, argument, Self::printed(title))
        }

        fn borrow_of(local: u32) -> KeptValueReports {
            let borrow = LocalBorrowAcrossRuns::new(Self::local(local), Self::local_borrow());
            KeptValueReports::new(Vec::new(), vec![borrow])
        }

        fn local_borrow() -> Diagnostic {
            Self::local_borrow_at(0)
        }

        fn local_borrow_at(start: usize) -> Diagnostic {
            Self::error(DiagnosticCode::LOCAL_BORROW, "borrowed", start).with_help("own help")
        }

        fn error(code: DiagnosticCode, title: &str, start: usize) -> Diagnostic {
            let span = Span::new(SourceId::new(0), start..start + 1);
            Diagnostic::error(code, title, Label::new(span, "here"))
        }

        fn titles(reports: KeptValueReports) -> Vec<String> {
            Self::titles_beside(reports, Diagnostics::default())
        }

        fn titles_beside(reports: KeptValueReports, found: Diagnostics) -> Vec<String> {
            (reports.joined_to(found).into_iter())
                .map(|diagnostic| diagnostic.title().to_string())
                .collect()
        }

        fn helps_of_the_local_borrow(reports: KeptValueReports) -> Vec<String> {
            Self::helps_of(Self::local_borrow(), reports)
        }

        fn helps_of(local_borrow: Diagnostic, reports: KeptValueReports) -> Vec<String> {
            let joined = reports.joined_to(local_borrow.into());
            (&joined)
                .into_iter()
                .filter(|diagnostic| diagnostic.code() == Some(&DiagnosticCode::LOCAL_BORROW))
                .flat_map(Diagnostic::helps)
                .map(|help| help.message().to_string())
                .collect()
        }
    }

    #[test]
    fn a_report_stays_when_a_later_run_finds_nothing() {
        let kept = ReportsFixture::kept_by(0, "first").followed_by(KeptValueReports::default());
        assert_eq!(ReportsFixture::titles(kept), ["first"]);
    }

    #[test]
    fn a_later_run_adds_the_report_of_another_call_at_the_same_span() {
        let later = ReportsFixture::kept_by(1, "second");
        let kept = ReportsFixture::kept_by(0, "first").followed_by(later);
        assert_eq!(ReportsFixture::titles(kept), ["first", "second"]);
    }

    #[test]
    fn a_later_report_of_the_same_argument_adds_no_report() {
        let later = ReportsFixture::kept("moved label", 1, KeptArgumentFixture::of_call(0));
        let kept = ReportsFixture::kept_by(0, "first").followed_by(later);
        assert_eq!(ReportsFixture::titles(kept), ["first"]);
    }

    #[test]
    fn a_later_local_borrow_drops_only_the_report_of_its_value() {
        let kept = ReportsFixture::kept_by(0, "returned")
            .followed_by(ReportsFixture::kept_by(1, "kept"))
            .followed_by(ReportsFixture::borrow_of(0));
        assert_eq!(ReportsFixture::titles(kept), ["kept"]);
    }

    #[test]
    fn the_other_value_of_an_argument_stays_when_a_local_borrow_drops_the_first() {
        let other = ReportsFixture::kept("other", 1, KeptArgumentFixture::of_call(0));
        let kept = ReportsFixture::kept_by(0, "returned")
            .followed_by(other)
            .followed_by(ReportsFixture::borrow_of(0));
        assert_eq!(ReportsFixture::titles(kept), ["other"]);
    }

    #[test]
    fn a_later_run_without_the_local_borrow_brings_the_report_back() {
        let kept = ReportsFixture::kept_by(0, "kept")
            .followed_by(ReportsFixture::borrow_of(0))
            .without_local_borrows()
            .followed_by(KeptValueReports::default());
        assert_eq!(ReportsFixture::titles(kept), ["kept"]);
    }

    #[test]
    fn a_local_borrow_that_stands_after_a_later_run_still_replaces_its_report() {
        let kept = ReportsFixture::kept_by(0, "kept")
            .followed_by(ReportsFixture::borrow_of(0))
            .retaining_local_borrows(|_| true)
            .followed_by(KeptValueReports::default());
        assert!(ReportsFixture::titles(kept).is_empty());
    }

    #[test]
    fn a_later_report_shows_for_an_argument_that_was_a_local_borrow() {
        let kept =
            ReportsFixture::local_borrow_kept_by(0).followed_by(ReportsFixture::kept_by(0, "kept"));
        assert_eq!(ReportsFixture::titles(kept), ["kept"]);
    }

    #[test]
    fn a_local_borrow_of_a_view_drops_each_report_of_the_viewed_value() {
        let direct = ReportsFixture::kept("direct", 0, KeptArgumentFixture::of_call(1));
        let kept = ReportsFixture::kept_through(7, "viewed")
            .followed_by(direct)
            .followed_by(ReportsFixture::borrow_of(7));
        assert!(ReportsFixture::titles(kept).is_empty());
    }

    #[test]
    fn a_local_borrow_takes_each_different_help_of_the_reports_it_replaces_once() {
        let again = ReportsFixture::kept("first", 0, KeptArgumentFixture::of_call(1));
        let other = ReportsFixture::kept("second", 0, KeptArgumentFixture::of_call(2));
        let kept = ReportsFixture::kept_by(0, "first")
            .followed_by(again)
            .followed_by(other)
            .followed_by(ReportsFixture::borrow_of(0));
        let helps = ReportsFixture::helps_of_the_local_borrow(kept);
        assert_eq!(helps, ["help of first", "help of second"]);
    }

    #[test]
    fn a_local_borrow_that_replaces_no_report_keeps_its_help() {
        let kept = ReportsFixture::kept_by(1, "kept").followed_by(ReportsFixture::borrow_of(0));
        let helps = ReportsFixture::helps_of_the_local_borrow(kept);
        assert_eq!(helps, ["own help"]);
    }

    #[test]
    fn a_local_borrow_at_another_place_keeps_its_help() {
        let kept = ReportsFixture::kept_by(0, "kept").followed_by(ReportsFixture::borrow_of(0));
        let helps = ReportsFixture::helps_of(ReportsFixture::local_borrow_at(5), kept);
        assert_eq!(helps, ["own help"]);
    }

    #[test]
    fn only_a_type_error_inside_a_reported_argument_is_left_out() {
        let mut found: Diagnostics =
            ReportsFixture::error(DiagnosticCode::MISMATCHED_TYPES, "inside", 3).into();
        found.push(ReportsFixture::error(
            DiagnosticCode::MISMATCHED_TYPES,
            "outside",
            20,
        ));
        found.push(ReportsFixture::error(
            DiagnosticCode::USE_AFTER_MOVE,
            "of another stage",
            3,
        ));
        let kept = ReportsFixture::kept_by(0, "kept");
        let titles = ReportsFixture::titles_beside(kept, found);
        assert_eq!(titles, ["outside", "of another stage", "kept"]);
    }

    #[test]
    fn a_type_error_inside_a_macro_call_stays_beside_an_argument_the_macro_writes() {
        let found = ReportsFixture::error(DiagnosticCode::MISMATCHED_TYPES, "inside", 3);
        let kept = ReportsFixture::kept("kept", 0, KeptArgumentFixture::of_macro_call(0));
        let titles = ReportsFixture::titles_beside(kept, found.into());
        assert_eq!(titles, ["inside", "kept"]);
    }
}
