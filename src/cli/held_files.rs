use std::path::{Path, PathBuf};

use rustc_hash::FxHashSet;

use super::program_file::ProgramFile;
use super::source_paths::SourcePaths;
use crate::source::{SourceId, SourceMap};

pub struct HeldFiles {
    canonical: FxHashSet<PathBuf>,
    next_source: SourceId,
}

impl HeldFiles {
    pub fn of(sources: &SourceMap) -> Self {
        let mut held = Self {
            canonical: FxHashSet::default(),
            next_source: SourceId::new(0),
        };
        held.hold_new_sources(sources);
        held
    }

    pub fn holds(&self, file: &Path) -> bool {
        ProgramFile::canonical(file).is_some_and(|canonical| self.canonical.contains(&canonical))
    }

    pub fn hold(&mut self, file: &Path) {
        self.canonical.extend(ProgramFile::canonical(file));
    }

    pub fn hold_new_sources(&mut self, sources: &SourceMap) {
        self.canonical
            .extend(SourcePaths::new(sources).canonical_from(self.next_source));
        self.next_source = sources.next_id();
    }
}
