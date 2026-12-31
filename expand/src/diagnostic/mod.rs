mod bounded_edits;
mod code;
mod code_stage;
mod code_table;
mod collection;
mod counted;
mod definition_errors;
mod distinct;
mod explanation;
mod finished_message;
mod helps;
mod label;
mod label_mark;
mod lint_explanations;
mod message_texts;
mod placed_name;
mod project_explanations;
mod quoted_form;
mod render;
mod rule_name;
mod severity;
mod similar_name;
mod source_window;
mod written_explanations;

pub use code::DiagnosticCode;
pub use code_stage::CodeStage;
pub use collection::Diagnostics;
pub use counted::Counted;
pub use definition_errors::DefinitionErrors;
pub use distinct::DistinctDiagnostics;
pub use explanation::Explanation;
pub use finished_message::FinishedMessage;
pub use helps::{
    FallbackHelp, HelpReplacement, OmissionOnceFixed, ProposedEdit, ProposedEdits, TrialFacts,
    TrialFactsAccess,
};
pub use label::{Help, Label, Suggestion};
pub use label_mark::LabelMark;
pub use placed_name::PlacedName;
pub use render::DiagnosticRenderer;
pub use rule_name::RuleName;
pub use severity::Severity;
pub use similar_name::SimilarName;

use std::rc::Rc;

use message_texts::MessageTexts;

use crate::core::Namespace;
use crate::source::SourceId;

#[derive(Clone, Debug)]
pub struct Diagnostic {
    report: Box<Report>,
}

#[derive(Clone, Debug)]
struct Report {
    severity: Severity,
    code: Option<DiagnosticCode>,
    title: String,
    primary: Label,
    secondary: Vec<Label>,
    notes: Vec<String>,
    helps: Vec<Help>,
    missing_name: Option<MissingName>,
    rule: Option<RuleName>,
    trial_facts: TrialFacts,
}

impl MessageTexts for Report {
    fn hold_a_placed_name(&self) -> bool {
        let Self {
            severity: _,
            code: _,
            title,
            primary,
            secondary,
            notes,
            helps,
            missing_name: _,
            rule: _,
            trial_facts: _,
        } = self;
        let mut labels = std::iter::once(primary).chain(secondary);
        PlacedName::is_in(title)
            || labels.any(MessageTexts::hold_a_placed_name)
            || notes.iter().any(|note| PlacedName::is_in(note))
            || helps.iter().any(MessageTexts::hold_a_placed_name)
    }

    fn texts_mut(&mut self) -> Vec<&mut String> {
        let Self {
            severity: _,
            code: _,
            title,
            primary,
            secondary,
            notes,
            helps,
            missing_name: _,
            rule: _,
            trial_facts: _,
        } = self;
        let labels = std::iter::once(primary).chain(secondary);
        std::iter::once(title)
            .chain(labels.flat_map(MessageTexts::texts_mut))
            .chain(notes)
            .chain(helps.iter_mut().flat_map(MessageTexts::texts_mut))
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissingName {
    pub name: Rc<str>,
    pub namespace: Namespace,
}

impl Diagnostic {
    pub fn error(code: DiagnosticCode, title: impl Into<String>, primary: Label) -> Self {
        Self::new(Severity::Error, Some(code), title, primary)
    }

    pub fn warning(code: DiagnosticCode, title: impl Into<String>, primary: Label) -> Self {
        Self::new(Severity::Warning, Some(code), title, primary)
    }

    pub fn note(title: impl Into<String>, primary: Label) -> Self {
        Self::new(Severity::Note, None, title, primary)
    }

    fn new(
        severity: Severity,
        code: Option<DiagnosticCode>,
        title: impl Into<String>,
        primary: Label,
    ) -> Self {
        Self {
            report: Box::new(Report {
                severity,
                code,
                title: title.into(),
                primary,
                secondary: Vec::new(),
                notes: Vec::new(),
                helps: Vec::new(),
                missing_name: None,
                rule: None,
                trial_facts: TrialFacts::default(),
            }),
        }
    }

    pub fn severity(&self) -> Severity {
        self.report.severity
    }

    pub fn with_label(mut self, label: Label) -> Self {
        self.report.secondary.push(label);
        self
    }

    pub fn without_labels_in(mut self, source: SourceId) -> Self {
        self.report
            .secondary
            .retain(|label| label.span().source() != source);
        self
    }

    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.report.notes.push(note.into());
        self
    }

    pub fn with_help(mut self, help: impl Into<Help>) -> Self {
        help.into().join(&mut self.report.helps);
        self
    }

    pub fn with_suggestion(self, help: impl Into<String>, suggestion: Suggestion) -> Self {
        self.with_help(Help::new(help.into()).with_suggestion(suggestion))
    }

    pub fn with_missing_name(mut self, missing: MissingName) -> Self {
        self.report.missing_name = Some(missing);
        self
    }

    pub fn missing_name(&self) -> Option<&MissingName> {
        self.report.missing_name.as_ref()
    }

    pub fn into_lint_warning(self, rule: RuleName) -> Self {
        let mut warning = self.into_severity(Severity::Warning);
        warning.report.rule = Some(rule);
        warning
    }

    pub fn into_severity(mut self, severity: Severity) -> Self {
        self.report.severity = severity;
        self
    }

    pub fn rule(&self) -> Option<&RuleName> {
        self.report.rule.as_ref()
    }

    pub fn code(&self) -> Option<&DiagnosticCode> {
        self.report.code.as_ref()
    }

    pub fn reports_the_error_of(&self, other: &Self) -> bool {
        self.code() == other.code() && self.primary().span() == other.primary().span()
    }

    pub fn title(&self) -> &str {
        &self.report.title
    }

    pub fn labels(&self) -> impl Iterator<Item = &Label> {
        std::iter::once(&self.report.primary).chain(&self.report.secondary)
    }

    pub fn primary(&self) -> &Label {
        &self.report.primary
    }

    pub fn notes(&self) -> &[String] {
        &self.report.notes
    }

    pub fn helps(&self) -> &[Help] {
        &self.report.helps
    }
}

#[cfg(test)]
mod tests {
    use super::{Diagnostic, DiagnosticCode, FallbackHelp, Help, Label, RuleName, Severity};
    use crate::source::{SourceId, Span};

    struct WarningFixture;

    impl WarningFixture {
        const RULE: &str = "unmatched-link";
        const TITLE: &str = "the van is parked";
        const HELP: &str = "move the van";
        const EARLIER: &str = "parked before";

        fn warning() -> Diagnostic {
            Self::error().into_severity(Severity::Warning)
        }

        fn lint_warning() -> Diagnostic {
            Self::error().into_lint_warning(RuleName::new(Self::RULE))
        }

        fn error() -> Diagnostic {
            let span = Span::new(SourceId::new(0), 0..4);
            Diagnostic::error(
                DiagnosticCode::UNMATCHED_LINK,
                Self::TITLE,
                Label::new(span, "here"),
            )
            .with_label(Label::new(span, Self::EARLIER))
            .with_help(Self::HELP)
        }
    }

    #[test]
    fn a_warning_has_the_warning_severity() {
        assert_eq!(WarningFixture::warning().severity(), Severity::Warning);
    }

    #[test]
    fn a_warning_keeps_the_code_message_labels_and_help_it_was_built_with() {
        let warning = WarningFixture::warning();
        assert_eq!(warning.code(), Some(&DiagnosticCode::UNMATCHED_LINK));
        assert_eq!(warning.title(), WarningFixture::TITLE);
        let labels: Vec<&str> = warning.labels().map(Label::message).collect();
        assert_eq!(labels, ["here", WarningFixture::EARLIER]);
        assert_eq!(warning.helps()[0].message(), WarningFixture::HELP);
    }

    #[test]
    fn a_warning_carries_no_lint_rule() {
        assert!(WarningFixture::warning().rule().is_none());
    }

    #[test]
    fn a_lint_warning_carries_its_lint_rule() {
        let rule = WarningFixture::lint_warning().rule().cloned();
        assert_eq!(rule, Some(RuleName::new(WarningFixture::RULE)));
    }

    struct HelpFixture;

    impl HelpFixture {
        const FALLBACK: &str = "convert it";
        const OWN: &str = "write a signature";

        fn bare() -> Diagnostic {
            let span = Span::new(SourceId::new(0), 0..4);
            Diagnostic::error(
                DiagnosticCode::MISMATCHED_TYPES,
                "mismatched types",
                Label::new(span, "here"),
            )
        }

        fn fallback() -> FallbackHelp {
            FallbackHelp {
                message: Self::FALLBACK.to_owned(),
                form: Span::new(SourceId::new(0), 0..4),
            }
        }

        fn messages(diagnostic: &Diagnostic) -> Vec<&str> {
            diagnostic.helps().iter().map(Help::message).collect()
        }
    }

    #[test]
    fn a_fallback_help_shows_when_no_other_help_does() {
        let diagnostic = HelpFixture::bare().with_help(HelpFixture::fallback());
        assert_eq!(HelpFixture::messages(&diagnostic), [HelpFixture::FALLBACK]);
    }

    #[test]
    fn a_later_help_displaces_a_fallback_help() {
        let diagnostic = HelpFixture::bare()
            .with_help(HelpFixture::fallback())
            .with_help(HelpFixture::OWN);
        assert_eq!(HelpFixture::messages(&diagnostic), [HelpFixture::OWN]);
    }

    #[test]
    fn a_fallback_help_after_another_help_does_not_show() {
        let diagnostic = HelpFixture::bare()
            .with_help(HelpFixture::OWN)
            .with_help(HelpFixture::fallback());
        assert_eq!(HelpFixture::messages(&diagnostic), [HelpFixture::OWN]);
    }
}
