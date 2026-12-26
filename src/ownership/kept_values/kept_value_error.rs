use crate::diagnostic::Diagnostic;

#[derive(Debug)]
pub(super) enum KeptValueError {
    Printed(Diagnostic),
    LeftToLocalBorrow,
}
