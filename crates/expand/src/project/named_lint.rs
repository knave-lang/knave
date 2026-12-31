use crate::diagnostic::DiagnosticCode;

pub(super) struct NamedLint<'e> {
    pub code: &'e DiagnosticCode,
    pub name: &'e str,
}
