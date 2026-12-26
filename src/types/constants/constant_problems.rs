use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::types::constants::ArithmeticFailure;
use crate::types::constants::ConstantFailure;

pub struct ConstantProblems;

impl ConstantProblems {
    pub fn failed(definition: &str, failure: &ConstantFailure) -> Diagnostic {
        match failure.cause {
            ArithmeticFailure::Overflow => Self::overflow(definition, failure),
            ArithmeticFailure::DivisionByZero => Self::division_by_zero(definition, failure),
        }
    }

    fn overflow(definition: &str, failure: &ConstantFailure) -> Diagnostic {
        let shown = failure.ty.shown();
        Diagnostic::error(
            DiagnosticCode::FAILING_CONSTANT,
            format!("the value of `{definition}` overflows `{shown}`"),
            Label::new(
                failure.operation,
                format!("the result does not fit in `{shown}`"),
            ),
        )
        .with_note(format!(
            "`{shown}` holds the integers {}",
            failure.ty.shown_range()
        ))
        .with_help("write operands whose result fits, or give them a type that holds the result")
    }

    fn division_by_zero(definition: &str, failure: &ConstantFailure) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::FAILING_CONSTANT,
            format!("the value of `{definition}` divides by zero"),
            Label::new(failure.operation, "the divisor is zero here"),
        )
        .with_help("divide by a value other than zero")
    }
}
