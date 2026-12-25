use crate::diagnostic::Diagnostic;
use crate::interpret::problems::InterpretProblems;
use crate::source::Span;

#[derive(Default)]
pub struct EarlierParts {
    pub earlier: Option<Earlier>,
    pub label: Option<EarlierLabel>,
}

pub struct Earlier {
    pub form: Span,
    pub part: Span,
}

pub struct EarlierLabel {
    pub text: String,
    pub part: Span,
}

impl EarlierParts {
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
