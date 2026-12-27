use crate::diagnostic::Diagnostic;
use crate::expand::shape::Shape;
use crate::reader::Form;

pub(super) struct MarkedHeadProblems;

impl MarkedHeadProblems {
    pub(super) fn second_yielded(shape: &Shape<'_>, parameter: &Form) -> Diagnostic {
        shape.malformed_with_help(
            parameter,
            "mark one parameter `yielded`, because an iterator yields one type of item",
        )
    }
}
