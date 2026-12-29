use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::source::Span;
use crate::types::missing_read::MissingRead;
use crate::types::pasted_type::SuggestedType;

pub(in crate::types) struct FieldBoundProblems {
    field_trait: String,
    generic: String,
    span: Span,
}

impl FieldBoundProblems {
    pub(in crate::types) fn new(field_trait: &str, generic: &str, span: Span) -> Self {
        Self {
            field_trait: field_trait.to_string(),
            generic: generic.to_string(),
            span,
        }
    }

    pub(in crate::types) fn missing(&self, read: &MissingRead) -> Diagnostic {
        match read {
            MissingRead::Open(read) => self.missing_open(read),
            MissingRead::Known(read) => self.missing_known(read),
        }
    }

    fn missing_open(&self, read: &str) -> Diagnostic {
        let bound = self.bound(read);
        self.unproven(&bound).with_help(format!(
            "add the trait and its read to the signature's `where`: `({} {bound}) {read}`",
            self.generic
        ))
    }

    fn missing_known(&self, read: &SuggestedType) -> Diagnostic {
        let shown = self.bound(read.shown.as_str());
        let written = self.bound(read.written.as_str());
        self.unproven(&shown).with_help(format!(
            "add the trait to the signature's `where`: `({} {written})`",
            self.generic
        ))
    }

    fn unproven(&self, bound: &str) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::MISSING_BOUND,
            format!("`{}` might not implement `{bound}`", self.generic),
            Label::new(self.span, format!("this needs `{bound}`")),
        )
    }

    fn bound(&self, read: &str) -> String {
        format!("({} {read})", self.field_trait)
    }
}
