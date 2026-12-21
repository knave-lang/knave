use super::implementor_list::ImplementorList;
use crate::diagnostic::{Counted, Diagnostic, DiagnosticCode, Label};
use crate::source::Span;

pub(super) struct OpenItemProblems<'a> {
    pub(super) trait_name: &'a str,
    pub(super) subject: &'a str,
    pub(super) subject_span: Span,
    pub(super) parameter: &'a str,
    pub(super) parameter_span: Span,
}

impl OpenItemProblems<'_> {
    pub(super) fn no_row(&self, implementors: &ImplementorList) -> Diagnostic {
        let (trait_name, subject, parameter) = (self.trait_name, self.subject, self.parameter);
        let diagnostic =
            self.cannot_infer(format!("`{trait_name}` is not implemented for `{subject}`"));
        (implementors.notes(trait_name).into_iter())
            .fold(diagnostic, Diagnostic::with_note)
            .with_help(format!(
                "write the type of `{parameter}`, as `({parameter} type)`, and pass a value that implements `{trait_name}` in place of this `{subject}`"
            ))
    }

    pub(super) fn several_rows(&self, rows: &[String], parameter_types: &[String]) -> Diagnostic {
        let (trait_name, subject, parameter) = (self.trait_name, self.subject, self.parameter);
        let implementations = Counted::noun(rows.len(), "implementation");
        let written: Vec<String> = (parameter_types.iter())
            .map(|parameter_type| format!("`({parameter} {parameter_type})`"))
            .collect();
        let written = if written.is_empty() {
            vec![format!("`({parameter} type)`")]
        } else {
            written
        };
        self.cannot_infer(format!(
            "`{trait_name}` has {implementations} for `{subject}`"
        ))
        .with_note(format!(
            "`{trait_name}` is implemented for `{subject}` by: {}",
            rows.join(", ")
        ))
        .with_help(format!(
            "write the type of `{parameter}`, as {}",
            written.join(" or ")
        ))
    }

    fn cannot_infer(&self, subject_label: String) -> Diagnostic {
        let parameter = self.parameter;
        Diagnostic::error(
            DiagnosticCode::CANNOT_INFER,
            format!("cannot infer the type of `{parameter}`"),
            Label::new(self.subject_span, subject_label),
        )
        .with_label(Label::new(
            self.parameter_span,
            format!("`{parameter}` has no written type"),
        ))
    }
}
