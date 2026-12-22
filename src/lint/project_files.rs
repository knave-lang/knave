use rustc_hash::FxHashMap;

use crate::source::SourceId;

#[derive(Default)]
pub struct ProjectFiles {
    files: FxHashMap<SourceId, ProjectFile>,
}

#[derive(Clone, Copy)]
pub struct ProjectFile {
    pub first_loaded: SourceId,
    pub role: FileRole,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileRole {
    LibraryRoot,
    Test,
    Other,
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
