use crate::diagnostic::Diagnostic;
use crate::expand::shape::Shape;
use crate::reader::Form;

pub(super) struct LentClauseProblems;

impl LentClauseProblems {
    pub(super) fn repeated(shape: &Shape<'_>, clause: &Form) -> Diagnostic {
        shape.malformed_with_help(
            clause,
            "remove it: a `rust` form states one `lent` rendering",
        )
    }
}
