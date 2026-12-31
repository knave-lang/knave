use super::planned_copy::PlannedCopy;
use crate::diagnostic::Diagnostic;
use crate::types::program::Definition;

pub(in crate::types) struct CopyFailure<'c> {
    pub(super) copy: &'c PlannedCopy,
    pub(super) reader: &'c Definition<'c>,
    pub(super) problem: Diagnostic,
}
