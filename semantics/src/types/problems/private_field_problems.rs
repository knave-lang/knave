use crate::core::{FieldLabel, ModulePath};
use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::source::Span;

pub(in crate::types) struct PrivateFieldProblems<'p> {
    owner: &'p str,
    module: &'p ModulePath,
}

impl<'p> PrivateFieldProblems<'p> {
    pub(in crate::types) fn new(owner: &'p str, module: &'p ModulePath) -> Self {
        Self { owner, module }
    }

    pub(in crate::types) fn private(
        &self,
        label: &FieldLabel,
        others: &[&FieldLabel],
    ) -> Diagnostic {
        self.refused_at(label.span, label, others)
    }

    pub(in crate::types) fn passed(
        &self,
        call: Span,
        label: &FieldLabel,
        others: &[&FieldLabel],
    ) -> Diagnostic {
        let read = format!("{} is read by name here", Self::quoted(label));
        (self.refused_at(call, label, others)).with_label(Label::new(label.span, read))
    }

    fn refused_at(&self, place: Span, label: &FieldLabel, others: &[&FieldLabel]) -> Diagnostic {
        let Self { owner, module } = self;
        let field = Self::quoted(label);
        let private = Diagnostic::error(
            DiagnosticCode::PRIVATE_FIELD,
            format!("the field {field} of `{owner}` is private to `{module}`"),
            Label::new(place, format!("`{owner}` is not exported")),
        )
        .with_help(format!(
            "export `{owner}` from `{module}`, or export a function that reads {field}"
        ));
        if others.is_empty() {
            return private;
        }
        private.with_note(self.others_note(others))
    }

    fn others_note(&self, others: &[&FieldLabel]) -> String {
        let fields: Vec<String> = others.iter().map(|label| Self::quoted(label)).collect();
        format!(
            "other private fields of `{}` here: {}",
            self.owner,
            fields.join(", ")
        )
    }

    fn quoted(label: &FieldLabel) -> String {
        format!("`{}`", label.spelled(&label.name))
    }
}
