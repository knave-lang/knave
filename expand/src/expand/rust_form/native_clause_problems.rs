use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::expand::rust_type::WordClause;
use crate::expand::shape::Shape;
use crate::reader::Form;

pub(super) struct NativeClauseProblems;

impl NativeClauseProblems {
    pub(super) fn outside_the_prelude(clause: &WordClause<'_>) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::NATIVE_CLAUSE_OUTSIDE_PRELUDE,
            "only the prelude can name the native of a `rust` form",
            Label::new(clause.form.span(), "this clause names a native"),
        )
        .with_help(format!(
            "remove `(native {})`: the template alone states what the form does",
            clause.word
        ))
    }

    pub(super) fn repeated(shape: &Shape<'_>, clause: &Form) -> Diagnostic {
        shape.malformed_with_help(clause, "remove it: a `rust` form names one native")
    }
}
