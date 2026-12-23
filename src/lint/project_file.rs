use super::file_role::FileRole;
use crate::source::SourceId;

#[derive(Clone, Copy)]
pub struct ProjectFile {
    pub first_loaded: SourceId,
    pub role: FileRole,
}
