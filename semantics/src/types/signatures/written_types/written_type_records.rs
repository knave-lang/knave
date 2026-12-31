use crate::diagnostic::Diagnostics;
use crate::types::open_read_facts::OpenReadFacts;
use crate::types::projection_check::ProjectionCheck;

pub(in crate::types) struct WrittenTypeRecords<'l> {
    pub(in crate::types) projection_check: &'l mut ProjectionCheck,
    pub(in crate::types) diagnostics: &'l mut Diagnostics,
    pub(in crate::types) reads: &'l mut OpenReadFacts,
}
