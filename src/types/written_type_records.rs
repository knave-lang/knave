use super::projection_check::ProjectionCheck;
use crate::diagnostic::Diagnostics;

pub(super) struct WrittenTypeRecords<'l> {
    pub(super) projection_check: &'l mut ProjectionCheck,
    pub(super) diagnostics: &'l mut Diagnostics,
}
