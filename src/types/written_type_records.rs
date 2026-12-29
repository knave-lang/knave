use super::open_read_facts::OpenReadFacts;
use super::projection_check::ProjectionCheck;
use crate::diagnostic::Diagnostics;

pub(super) struct WrittenTypeRecords<'l> {
    pub(super) projection_check: &'l mut ProjectionCheck,
    pub(super) diagnostics: &'l mut Diagnostics,
    pub(super) reads: &'l mut OpenReadFacts,
}
