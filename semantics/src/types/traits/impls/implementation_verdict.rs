use crate::diagnostic::{Diagnostic, Diagnostics};

pub(in crate::types) enum ImplementationVerdict {
    Rejected(Diagnostic),
    Accepted(Diagnostics),
}
