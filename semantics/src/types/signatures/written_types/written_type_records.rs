use crate::diagnostic::Diagnostics;
use crate::types::fields::OpenReadFacts;
use crate::types::traits::ProjectionCheck;

pub(in crate::types) struct WrittenTypeRecords<'l> {
    pub(in crate::types) projection_check: &'l mut ProjectionCheck,
    pub(in crate::types) diagnostics: &'l mut Diagnostics,
    pub(in crate::types) reads: &'l mut OpenReadFacts,
}
