use std::path::{Path, PathBuf};

use super::program_file::ProgramFile;
use crate::source::{SourceId, SourceMap};

pub struct SourcePaths<'s> {
    sources: &'s SourceMap,
}

impl<'s> SourcePaths<'s> {
    pub fn new(sources: &'s SourceMap) -> Self {
        Self { sources }
    }

    pub fn canonical(&self, source: SourceId) -> Option<PathBuf> {
        ProgramFile::canonical(Path::new(self.sources.file(source).name()))
    }

    pub fn canonical_from(&self, first: SourceId) -> impl Iterator<Item = PathBuf> {
        (first.index()..self.sources.next_id().index())
            .filter_map(|index| self.canonical(SourceId::new(index)))
    }
}
