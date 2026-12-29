use super::kept_argument::KeptArgument;
use super::kept_value_error::KeptValueError;
use super::reached_storage::ReachedStorage;
use super::storage_place::StoragePlace;
use crate::diagnostic::{CodeStage, Diagnostic, DiagnosticCode};

#[derive(Debug)]
pub(super) struct KeptValueReport {
    storage: ReachedStorage,
    arguments: Vec<KeptArgument>,
    error: KeptValueError,
}

impl KeptValueReport {
    pub(super) fn new(
        storage: ReachedStorage,
        argument: Option<KeptArgument>,
        error: KeptValueError,
    ) -> Self {
        Self {
            storage,
            arguments: argument.into_iter().collect(),
            error,
        }
    }

    pub(super) fn join(&mut self, other: Self) {
        self.arguments.extend(other.arguments);
        self.storage.join(other.storage);
        if self.printed_error().is_none() {
            self.error = other.error;
        }
    }

    pub(super) fn printed_error(&self) -> Option<&Diagnostic> {
        match &self.error {
            KeptValueError::Printed(diagnostic) => Some(diagnostic),
            KeptValueError::LeftToLocalBorrow => None,
        }
    }

    pub(super) fn is_stored_in_one_of(&self, storages: &[StoragePlace]) -> bool {
        self.storage.is_one_of(storages)
    }

    pub(super) fn storage_reached_through(&self, place: StoragePlace) -> Option<StoragePlace> {
        self.storage.reached_through(place)
    }

    pub(super) fn shares_an_argument_with(&self, other: &Self) -> bool {
        (self.arguments.iter()).any(|argument| other.arguments.contains(argument))
    }

    pub(super) fn covers(&self, diagnostic: &Diagnostic) -> bool {
        let has_the_same_cause = (diagnostic.code()).is_some_and(|code| {
            CodeStage::TYPES.contains(code) || *code == DiagnosticCode::OUTLIVED_VALUE
        });
        has_the_same_cause
            && (self.arguments.iter()).any(|argument| argument.holds(diagnostic.primary().span()))
    }
}

#[cfg(test)]
mod tests {
    use super::super::kept_argument_fixture::KeptArgumentFixture;
    use super::{KeptArgument, KeptValueError, KeptValueReport, ReachedStorage, StoragePlace};
    use crate::core::BindingId;
    use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};

    struct ReportFixture;

    impl ReportFixture {
        const VALUE: u32 = 0;

        fn local(index: u32) -> StoragePlace {
            StoragePlace::Local(BindingId::from_index(index))
        }

        fn reached_through(place: StoragePlace) -> KeptValueReport {
            Self::report(place, KeptArgumentFixture::of_call(0))
        }

        fn kept_by(argument: KeptArgument) -> KeptValueReport {
            Self::report(Self::local(Self::VALUE), argument)
        }

        fn report(place: StoragePlace, argument: KeptArgument) -> KeptValueReport {
            KeptValueReport::new(
                ReachedStorage::new(Self::local(Self::VALUE), [place]),
                Some(argument),
                KeptValueError::LeftToLocalBorrow,
            )
        }

        fn type_error_at_the_macro_call() -> Diagnostic {
            Self::error_at_the_macro_call(DiagnosticCode::MISMATCHED_TYPES)
        }

        fn error_at_the_macro_call(code: DiagnosticCode) -> Diagnostic {
            let label = Label::new(KeptArgumentFixture::span(0..9), "here");
            Diagnostic::error(code, "refused", label)
        }
    }

    #[test]
    fn a_joined_report_covers_a_type_error_in_each_argument() {
        let mut report = ReportFixture::kept_by(KeptArgumentFixture::of_call(0));
        let error = ReportFixture::type_error_at_the_macro_call();
        assert!(!report.covers(&error));
        report.join(ReportFixture::kept_by(KeptArgumentFixture::of_macro_call(
            1,
        )));
        assert!(report.covers(&error));
    }

    #[test]
    fn a_report_covers_an_outlived_value_in_its_argument_but_no_other_loan_error() {
        let report = ReportFixture::kept_by(KeptArgumentFixture::of_macro_call(1));
        let covers = |code| report.covers(&ReportFixture::error_at_the_macro_call(code));
        assert!(covers(DiagnosticCode::OUTLIVED_VALUE));
        assert!(!covers(DiagnosticCode::CONFLICTS_WITH_LOAN));
    }

    #[test]
    fn a_joined_report_reaches_its_value_through_each_place() {
        let [first, second] = [ReportFixture::local(1), ReportFixture::local(2)];
        let mut report = ReportFixture::reached_through(first);
        report.join(ReportFixture::reached_through(second));
        let storage = Some(ReportFixture::local(ReportFixture::VALUE));
        assert_eq!(report.storage_reached_through(first), storage);
        assert_eq!(report.storage_reached_through(second), storage);
    }
}
