use super::kept_argument::KeptArgument;
use super::storage_place::StoragePlace;
use crate::diagnostic::{CodeStage, Diagnostic};

#[derive(Debug)]
pub(super) struct KeptValueReport {
    pub(super) storage: StoragePlace,
    pub(super) places: Vec<StoragePlace>,
    pub(super) arguments: Vec<KeptArgument>,
    pub(super) diagnostic: Option<Diagnostic>,
}

impl KeptValueReport {
    pub(super) fn join(&mut self, other: Self) {
        self.arguments.extend(other.arguments);
        self.places.extend(other.places);
        self.diagnostic = self.diagnostic.take().or(other.diagnostic);
    }

    pub(super) fn shares_an_argument_with(&self, other: &Self) -> bool {
        (self.arguments.iter()).any(|argument| other.arguments.contains(argument))
    }

    pub(super) fn covers(&self, diagnostic: &Diagnostic) -> bool {
        let is_type_error = (diagnostic.code()).is_some_and(|code| CodeStage::TYPES.contains(code));
        is_type_error
            && (self.arguments.iter()).any(|argument| argument.holds(diagnostic.primary().span()))
    }
}

#[cfg(test)]
mod tests {
    use super::{KeptArgument, KeptValueReport, StoragePlace};
    use crate::core::BindingId;
    use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
    use crate::source::{SourceId, Span};

    struct ReportFixture;

    impl ReportFixture {
        fn local(index: u32) -> StoragePlace {
            StoragePlace::Local(BindingId::from_index(index))
        }

        fn reached_through(place: StoragePlace) -> KeptValueReport {
            KeptValueReport {
                places: vec![place],
                ..Self::kept_by(KeptArgument::of_call(0))
            }
        }

        fn kept_by(argument: KeptArgument) -> KeptValueReport {
            KeptValueReport {
                storage: Self::local(0),
                places: Vec::new(),
                arguments: vec![argument],
                diagnostic: None,
            }
        }

        fn type_error_at_the_macro_call() -> Diagnostic {
            let label = Label::new(Span::new(SourceId::new(0), 0..9), "here");
            Diagnostic::error(DiagnosticCode::MISMATCHED_TYPES, "mismatched", label)
        }
    }

    #[test]
    fn a_joined_report_covers_a_type_error_in_each_argument() {
        let mut report = ReportFixture::kept_by(KeptArgument::of_call(0));
        let error = ReportFixture::type_error_at_the_macro_call();
        assert!(!report.covers(&error));
        report.join(ReportFixture::kept_by(KeptArgument::of_macro_call(1)));
        assert!(report.covers(&error));
    }

    #[test]
    fn a_joined_report_reaches_its_value_through_each_place() {
        let [first, second] = [ReportFixture::local(1), ReportFixture::local(2)];
        let mut report = ReportFixture::reached_through(first);
        report.join(ReportFixture::reached_through(second));
        assert_eq!(report.places, [first, second]);
    }
}
