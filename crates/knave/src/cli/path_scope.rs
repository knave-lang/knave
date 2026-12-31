use std::path::{Path, PathBuf};

use super::program_file::ProgramFile;
use super::source_paths::SourcePaths;
use crate::diagnostic::{CodeStage, Diagnostic, Diagnostics};
use crate::source::SourceMap;

pub struct PathScope {
    path: Option<PathBuf>,
}

impl PathScope {
    pub fn everything() -> Self {
        Self { path: None }
    }

    pub fn under(path: &Path) -> Self {
        Self {
            path: ProgramFile::canonical(path),
        }
    }

    pub fn kept(&self, sources: &SourceMap, diagnostics: Diagnostics) -> Diagnostics {
        let paths = SourcePaths::new(sources);
        let mut kept = diagnostics;
        kept.retain(|diagnostic| self.holds(&paths, diagnostic));
        kept
    }

    pub fn without_outside_lints(
        &self,
        sources: &SourceMap,
        diagnostics: Diagnostics,
    ) -> Diagnostics {
        let paths = SourcePaths::new(sources);
        let mut kept = diagnostics;
        kept.retain(|diagnostic| {
            !CodeStage::LINTS.reports(diagnostic) || self.holds(&paths, diagnostic)
        });
        kept
    }

    fn holds(&self, paths: &SourcePaths<'_>, diagnostic: &Diagnostic) -> bool {
        self.path.as_ref().is_none_or(|path| {
            paths
                .canonical(diagnostic.primary().span().source())
                .is_some_and(|written| written.starts_with(path))
        })
    }
}
