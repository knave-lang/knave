use rustc_hash::FxHashMap;

use super::file_role::FileRole;
use super::project_file::ProjectFile;
use crate::source::SourceId;

#[derive(Default)]
pub struct ProjectFiles {
    files: FxHashMap<SourceId, ProjectFile>,
}

impl ProjectFiles {
    pub fn add(&mut self, source: SourceId, file: ProjectFile) {
        self.files.insert(source, file);
    }

    pub fn role(&self, source: SourceId) -> FileRole {
        self.files
            .get(&source)
            .map_or(FileRole::Other, |file| file.role)
    }

    pub fn first_loaded(&self, source: SourceId) -> SourceId {
        self.files
            .get(&source)
            .map_or(source, |file| file.first_loaded)
    }
}
