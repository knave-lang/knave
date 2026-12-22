use super::result_literal_default::ResultLiteralDefault;
use super::result_literal_default_problems::ResultLiteralDefaultProblems;
use crate::diagnostic::{Diagnostic, DiagnosticCode};

pub(super) struct ResultExplanation {
    note: String,
    help: String,
}

impl ResultExplanation {
    pub(super) fn of(default: &ResultLiteralDefault) -> Self {
        Self {
            note: ResultLiteralDefaultProblems::note(default),
            help: ResultLiteralDefaultProblems::help(default),
        }
    }

    pub(super) fn added_to(self, mismatch: Diagnostic) -> Diagnostic {
        mismatch.with_note(self.note).with_help(self.help)
    }

    pub(super) fn removed_from(&self, mismatch: &Diagnostic) -> Diagnostic {
        let bare = Diagnostic::error(
            DiagnosticCode::MISMATCHED_TYPES,
            mismatch.title(),
            mismatch.primary().clone(),
        );
        let labeled =
            (mismatch.labels().skip(1).cloned()).fold(bare, |kept, label| kept.with_label(label));
        let other_notes = mismatch.notes().iter().filter(|note| **note != self.note);
        let noted = other_notes.fold(labeled, |kept, note| kept.with_note(note));
        let other_helps = (mismatch.helps().iter()).filter(|help| help.message() != self.help);
        other_helps.fold(noted, |kept, help| kept.with_help(help.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::ResultExplanation;
    use crate::diagnostic::{Diagnostic, DiagnosticCode, Help, Label};
    use crate::source::{SourceId, Span};

    struct MismatchFixture;

    impl MismatchFixture {
        const LABEL: &str = "expected because of this signature";
        const NOTE: &str = "another note";
        const HELP: &str = "another help";

        fn mismatch() -> Diagnostic {
            let span = Span::new(SourceId::new(0), 0..4);
            Diagnostic::error(
                DiagnosticCode::MISMATCHED_TYPES,
                "mismatched types",
                Label::new(span, "here"),
            )
            .with_label(Label::new(span, Self::LABEL))
            .with_note(Self::NOTE)
            .with_help(Self::HELP)
        }

        fn explanation() -> ResultExplanation {
            ResultExplanation {
                note: "the result defaulted".to_owned(),
                help: "write a signature".to_owned(),
            }
        }
    }

    #[test]
    fn removing_an_explanation_keeps_the_rest_of_the_mismatch() {
        let explained = MismatchFixture::explanation().added_to(MismatchFixture::mismatch());
        let kept = MismatchFixture::explanation().removed_from(&explained);
        let labels: Vec<&str> = kept.labels().map(Label::message).collect();
        let helps: Vec<&str> = kept.helps().iter().map(Help::message).collect();
        assert_eq!(labels, ["here", MismatchFixture::LABEL]);
        assert_eq!(kept.notes(), [MismatchFixture::NOTE]);
        assert_eq!(helps, [MismatchFixture::HELP]);
    }
}
