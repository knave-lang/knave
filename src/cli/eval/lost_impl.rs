use crate::diagnostic::{Diagnostic, DiagnosticCode, Diagnostics};

pub struct LostImpl;

impl LostImpl {
    const TYPE_ERRORS: [DiagnosticCode; 5] = [
        DiagnosticCode::MISMATCHED_TYPES,
        DiagnosticCode::MISSING_TRAIT,
        DiagnosticCode::BLOCKED_DERIVE,
        DiagnosticCode::SUPERTRAIT,
        DiagnosticCode::CLAUSE_MISSES_BOUND,
    ];

    pub fn may_cause_any(errors: &Diagnostics) -> bool {
        errors.into_iter().any(Self::may_cause)
    }

    fn may_cause(error: &Diagnostic) -> bool {
        let code = error.code();
        code.is_some_and(|code| Self::TYPE_ERRORS.contains(code))
    }
}
