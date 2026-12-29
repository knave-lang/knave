use super::LendingExpression;
use crate::types::{PassedCall, TemplateTies, TypedArgument, TypedProgram};

pub struct TiedLoans;

impl TiedLoans {
    pub fn positions(program: &TypedProgram, call: &PassedCall<'_>) -> Vec<usize> {
        program
            .templates
            .borrows
            .read_template(call.callee, Vec::new(), |_, ties| {
                ties.map_or_else(Vec::new, |ties| Self::lent(call.arguments, ties))
            })
    }

    fn lent(arguments: &[TypedArgument], ties: &TemplateTies) -> Vec<usize> {
        (0..arguments.len())
            .filter(|position| {
                ties.tie_at(*position).is_some()
                    && LendingExpression::argument_lends_a_temporary(&arguments[*position])
            })
            .collect()
    }
}
