use std::path::{Path, PathBuf};

use super::program_file::ProgramFile;
use super::source_paths::SourcePaths;
use crate::diagnostic::Diagnostics;
use crate::source::SourceMap;

pub struct PathScope {
    path: Option<PathBuf>,
}

impl PathScope {
    pub fn whole_project() -> Self {
        Self { path: None }
    }

    pub fn under(path: &Path) -> Self {
        Self {
            path: ProgramFile::canonical(path),
        }
    }

    pub fn kept(&self, sources: &SourceMap, diagnostics: Diagnostics) -> Diagnostics {
        let Some(path) = &self.path else {
            return diagnostics;
        };
        let paths = SourcePaths::new(sources);
        let mut kept = diagnostics;
        kept.retain(|diagnostic| {
            paths
                .canonical(diagnostic.primary().span().source())
                .is_some_and(|written| written.starts_with(path))
        });
        kept
    }
}
