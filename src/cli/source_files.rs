mod link_pass;
#[cfg(test)]
mod linked_folder;
mod real_path_pass;
mod source_pass;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::diagnostic_output::StandardErrorMessages;
use super::exit_status::ExitStatus;
use super::located_project::LocatedProject;
use super::program_file::ProgramFile;
use super::skipped_directory::SkippedDirectory;
use super::tree_bounds::TreeBounds;
use super::unreadable_file::UnreadableFile;
use super::working_directory::WorkingDirectory;
use crate::language::Language;
use crate::modules::ProjectTree;
use link_pass::LinkPass;
use real_path_pass::RealPathPass;
use source_pass::SourcePass;

pub struct SourceFiles {
    root: PathBuf,
    bounds: TreeBounds,
    skipped: SkippedDirectory,
    left_out: Vec<PathBuf>,
}

impl SourceFiles {
    pub fn under(root: PathBuf, project: &LocatedProject) -> Self {
        let root = Self::walked_root(root);
        let placement = project.placement();
        let left_out = [placement.tasks_directory(), placement.tests_directory()]
            .iter()
            .filter_map(|directory| ProgramFile::canonical(directory))
            .collect();
        Self {
            skipped: SkippedDirectory::for_walk_of(&root),
            bounds: TreeBounds::of(&root),
            root,
            left_out,
        }
    }

    pub fn real_paths_first(&self) -> Result<Vec<PathBuf>, ExitStatus> {
        let mut real_paths = RealPathPass::inside(ProgramFile::canonical(&self.root));
        self.walk(&self.root, &mut real_paths)?;
        let mut links = LinkPass::after(real_paths);
        self.walk(&self.root, &mut links)?;
        Ok(links.into_files_real_paths_first())
    }

    pub fn relative<'f>(&self, file: &'f Path) -> Option<&'f Path> {
        file.strip_prefix(&self.root).ok()
    }

    fn walked_root(root: PathBuf) -> PathBuf {
        if root.as_os_str().is_empty() {
            WorkingDirectory::path().to_path_buf()
        } else {
            root
        }
    }

    fn walk(&self, directory: &Path, pass: &mut impl SourcePass) -> Result<(), ExitStatus> {
        let unreadable = |error: io::Error| {
            UnreadableFile::new(directory, &error).report_to(&StandardErrorMessages)
        };
        for entry in fs::read_dir(directory).map_err(unreadable)? {
            self.visit_entry(entry.map_err(unreadable)?.path(), pass)?;
        }
        Ok(())
    }

    fn visit_entry(&self, path: PathBuf, pass: &mut impl SourcePass) -> Result<(), ExitStatus> {
        if path.is_dir() {
            return self.walk_inside(&path, pass);
        }
        if Self::is_source(&path) {
            pass.keep(path);
        }
        Ok(())
    }

    fn walk_inside(&self, folder: &Path, pass: &mut impl SourcePass) -> Result<(), ExitStatus> {
        let first_entry = self
            .walked_folder(folder)
            .is_some_and(|canonical| pass.record_entry(folder, canonical));
        if first_entry {
            self.walk(folder, pass)?;
        }
        Ok(())
    }

    fn walked_folder(&self, directory: &Path) -> Option<PathBuf> {
        self.walks_into(directory)
            .then(|| ProgramFile::canonical(directory))
            .flatten()
    }

    fn walks_into(&self, directory: &Path) -> bool {
        match self.bounds.inside(directory) {
            Some(directory) => {
                !self.skipped.is_skipped(&directory)
                    && !self.left_out.contains(&directory)
                    && !ProjectTree::holds_a_project(&directory)
            }
            None => false,
        }
    }

    fn is_source(file: &Path) -> bool {
        file.extension()
            .is_some_and(|extension| extension == Language::EXTENSION)
            && !ProgramFile::is_project_file(file)
    }
}
