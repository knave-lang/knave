use std::borrow::Cow;

use super::message_texts::MessageTexts;
use super::placed_name::PlacedName;
use super::{FallbackHelp, LabelMark};
use crate::source::Span;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Label {
    span: Span,
    message: String,
    mark: Option<LabelMark>,
}

impl Label {
    pub fn new(span: Span, message: impl Into<String>) -> Self {
        Self {
            span,
            message: message.into(),
            mark: None,
        }
    }

    pub fn at_macro_call(span: Span, message: impl Into<String>) -> Self {
        Self::new(span, message).marked(LabelMark::MacroCall)
    }

    pub fn at_cause(span: Span, message: impl Into<String>) -> Self {
        Self::new(span, message).marked(LabelMark::Cause)
    }

    pub fn in_a_definition(self) -> Self {
        self.marked(LabelMark::Definition)
    }

    fn marked(self, mark: LabelMark) -> Self {
        Self {
            mark: Some(mark),
            ..self
        }
    }

    pub fn marks(&self, mark: LabelMark) -> bool {
        self.mark == Some(mark)
    }

    pub fn span(&self) -> Span {
        self.span
    }

    pub fn message(&self) -> &str {
        &self.message
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Edit {
    span: Span,
    replacement: String,
}

impl Edit {
    pub fn span(&self) -> Span {
        self.span
    }

    pub fn replacement(&self) -> &str {
        &self.replacement
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Suggestion {
    edits: Vec<Edit>,
}

impl Suggestion {
    pub fn new(span: Span, replacement: impl Into<String>) -> Self {
        Self {
            edits: vec![Edit {
                span,
                replacement: replacement.into(),
            }],
        }
    }

    pub fn wrapping(span: Span, opening: impl Into<String>, closing: impl Into<String>) -> Self {
        Self {
            edits: vec![
                Edit {
                    span: span.start(),
                    replacement: opening.into(),
                },
                Edit {
                    span: span.end(),
                    replacement: closing.into(),
                },
            ],
        }
    }

    pub fn and(mut self, other: Self) -> Self {
        self.edits.extend(other.edits);
        self
    }

    pub fn edits(&self) -> &[Edit] {
        &self.edits
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Help {
    message: String,
    suggestion: Option<Suggestion>,
    quoted_form: Option<Span>,
    placeholder: &'static str,
    precedence: HelpPrecedence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum HelpPrecedence {
    Own,
    Fallback,
}

impl Help {
    pub const QUOTED_FORM: &str = "{form}";

    pub fn new(message: String) -> Self {
        Self {
            message,
            suggestion: None,
            quoted_form: None,
            placeholder: Self::QUOTED_FORM,
            precedence: HelpPrecedence::Own,
        }
    }

    pub fn quoting(message: String, form: Span) -> Self {
        Self {
            quoted_form: Some(form),
            ..Self::new(message)
        }
    }

    pub fn rendered(&self, form_text: impl FnOnce(Span) -> String) -> Cow<'_, str> {
        match self.quoted_form {
            Some(form) => Cow::Owned(self.message.replace(self.placeholder, &form_text(form))),
            None => Cow::Borrowed(&self.message),
        }
    }

    pub fn with_suggestion(self, suggestion: Suggestion) -> Self {
        Self {
            suggestion: Some(suggestion),
            ..self
        }
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn suggestion(&self) -> Option<&Suggestion> {
        self.suggestion.as_ref()
    }

    pub(super) fn join(self, helps: &mut Vec<Help>) {
        match self.precedence {
            HelpPrecedence::Fallback if helps.iter().any(Self::is_own) => {}
            HelpPrecedence::Fallback => helps.push(self),
            HelpPrecedence::Own => {
                helps.retain(Self::is_own);
                helps.push(self);
            }
        }
    }

    fn is_own(&self) -> bool {
        self.precedence == HelpPrecedence::Own
    }
}

impl MessageTexts for Label {
    fn hold_a_placed_name(&self) -> bool {
        let Self {
            span: _,
            message,
            mark: _,
        } = self;
        PlacedName::is_in(message)
    }

    fn texts_mut(&mut self) -> Vec<&mut String> {
        let Self {
            span: _,
            message,
            mark: _,
        } = self;
        vec![message]
    }
}

impl MessageTexts for Help {
    fn hold_a_placed_name(&self) -> bool {
        let Self {
            message,
            suggestion,
            quoted_form: _,
            placeholder: _,
            precedence: _,
        } = self;
        PlacedName::is_in(message) || suggestion.iter().any(MessageTexts::hold_a_placed_name)
    }

    fn texts_mut(&mut self) -> Vec<&mut String> {
        let Self {
            message,
            suggestion,
            quoted_form: _,
            placeholder: _,
            precedence: _,
        } = self;
        std::iter::once(message)
            .chain(suggestion.iter_mut().flat_map(MessageTexts::texts_mut))
            .collect()
    }
}

impl MessageTexts for Suggestion {
    fn hold_a_placed_name(&self) -> bool {
        let Self { edits } = self;
        edits.iter().any(MessageTexts::hold_a_placed_name)
    }

    fn texts_mut(&mut self) -> Vec<&mut String> {
        let Self { edits } = self;
        edits.iter_mut().flat_map(MessageTexts::texts_mut).collect()
    }
}

impl MessageTexts for Edit {
    fn hold_a_placed_name(&self) -> bool {
        let Self {
            span: _,
            replacement,
        } = self;
        PlacedName::is_in(replacement)
    }

    fn texts_mut(&mut self) -> Vec<&mut String> {
        let Self {
            span: _,
            replacement,
        } = self;
        vec![replacement]
    }
}

impl From<FallbackHelp> for Help {
    fn from(help: FallbackHelp) -> Self {
        Self {
            placeholder: FallbackHelp::WRITTEN_VALUE,
            precedence: HelpPrecedence::Fallback,
            ..Self::quoting(help.message, help.form)
        }
    }
}

impl From<String> for Help {
    fn from(message: String) -> Self {
        Self::new(message)
    }
}

impl From<&str> for Help {
    fn from(message: &str) -> Self {
        Self::new(message.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::{Label, LabelMark};
    use crate::source::{SourceId, Span};

    struct LabelFixture;

    impl LabelFixture {
        fn span() -> Span {
            Span::new(SourceId::new(0), 0..1)
        }
    }

    #[test]
    fn a_label_at_a_macro_call_marks_the_call() {
        assert!(Label::at_macro_call(LabelFixture::span(), "call").marks(LabelMark::MacroCall));
    }

    #[test]
    fn a_plain_label_marks_no_macro_call() {
        assert!(!Label::new(LabelFixture::span(), "plain").marks(LabelMark::MacroCall));
    }
}
