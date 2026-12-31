use super::shape::Shape;
use crate::diagnostic::Diagnostic;
use crate::reader::Form;

pub struct ImplProblems;

impl ImplProblems {
    pub fn trait_with_errors(shape: &Shape, form: &Form, trait_name: &str) -> Diagnostic {
        shape.malformed_with_help(
            form,
            format!("fix the errors in the definition of `{trait_name}`"),
        )
    }
}
