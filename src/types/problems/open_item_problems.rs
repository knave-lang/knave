use crate::diagnostic::{Counted, Diagnostic, DiagnosticCode, Label};
use crate::types::implementor_list::ImplementorList;
use crate::types::open_item_site::OpenItemSite;
use crate::types::pasted_type::PastedType;

pub(in crate::types) struct OpenItemProblems<'a> {
    site: OpenItemSite<'a>,
}

impl<'a> OpenItemProblems<'a> {
    pub(in crate::types) fn new(site: OpenItemSite<'a>) -> Self {
        Self { site }
    }

    pub(in crate::types) fn no_row(&self, implementors: &ImplementorList) -> Diagnostic {
        let (trait_name, subject, parameter) =
            (self.site.trait_name, self.site.subject, self.site.parameter);
        let diagnostic =
            self.cannot_infer(format!("`{trait_name}` is not implemented for `{subject}`"));
        (implementors.notes(trait_name).into_iter())
            .fold(diagnostic, Diagnostic::with_note)
            .with_help(format!(
                "write the type of `{parameter}`, as `({parameter} type)`, and pass a value that implements `{trait_name}` in place of this `{subject}`"
            ))
    }

    pub(in crate::types) fn several_rows(
        &self,
        rows: &[String],
        parameter_types: &[PastedType],
    ) -> Diagnostic {
        let (trait_name, subject, parameter) =
            (self.site.trait_name, self.site.subject, self.site.parameter);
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
        let parameter = self.site.parameter;
        Diagnostic::error(
            DiagnosticCode::CANNOT_INFER,
            format!("cannot infer the type of `{parameter}`"),
            Label::new(self.site.subject_span, subject_label),
        )
        .with_label(Label::new(
            self.site.parameter_span,
            format!("`{parameter}` has no written type"),
        ))
    }
}
