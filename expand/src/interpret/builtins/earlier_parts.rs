use crate::diagnostic::Diagnostic;
use crate::interpret::problems::InterpretProblems;
use crate::source::Span;

#[derive(Default)]
pub struct EarlierParts {
    earlier: Option<Earlier>,
    label: Option<EarlierLabel>,
}

struct Earlier {
    form: Span,
    part: Span,
}

struct EarlierLabel {
    text: String,
    part: Span,
}

impl EarlierParts {
    pub fn with_form(self, form: Span, part: Span) -> Self {
        Self {
            earlier: Some(Earlier { form, part }),
            ..self
        }
    }

    pub fn with_label(self, text: String, part: Span) -> Self {
        Self {
            label: Some(EarlierLabel { text, part }),
            ..self
        }
    }

    pub fn paired(self) -> Result<Self, Diagnostic> {
        match (&self.earlier, &self.label) {
            (Some(earlier), None) => Err(InterpretProblems::missing_earlier_label(earlier.part)),
            (None, Some(label)) => Err(InterpretProblems::stray_earlier_label(label.part)),
            _ => Ok(self),
        }
    }

    pub fn into_labelled_form(self) -> Option<(Span, String)> {
        self.earlier
            .zip(self.label)
            .map(|(earlier, label)| (earlier.form, label.text))
    }
}
