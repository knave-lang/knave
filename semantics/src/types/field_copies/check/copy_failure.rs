use crate::diagnostic::Diagnostic;
use crate::types::field_copies::PlannedCopy;
use crate::types::program::Definition;

pub(in crate::types) struct CopyFailure<'c> {
    pub(in crate::types::field_copies) copy: &'c PlannedCopy,
    pub(in crate::types::field_copies) reader: &'c Definition<'c>,
    pub(in crate::types::field_copies) problem: Diagnostic,
}
