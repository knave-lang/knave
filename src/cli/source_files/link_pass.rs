use std::path::{Path, PathBuf};

use rustc_hash::FxHashSet;

use super::real_path_pass::RealPathPass;
use super::source_pass::SourcePass;

pub struct LinkPass {
    real_paths: RealPathPass,
    entered: FxHashSet<PathBuf>,
    files: Vec<PathBuf>,
}

impl LinkPass {
    pub fn after(real_paths: RealPathPass) -> Self {
        Self {
            real_paths,
            entered: FxHashSet::default(),
            files: Vec::new(),
        }
    }

    pub fn into_files_real_paths_first(mut self) -> Vec<PathBuf> {
        self.files.sort();
        let mut files = self.real_paths.into_sorted_files();
        files.append(&mut self.files);
        files
    }

    fn links_to_an_entered_folder(&self, folder: &Path, canonical: &Path) -> bool {
        folder.is_symlink() && self.real_paths.entered(canonical)
    }
}

impl SourcePass for LinkPass {
    fn record_entry(&mut self, folder: &Path, canonical: PathBuf) -> bool {
        !self.links_to_an_entered_folder(folder, &canonical) && self.entered.insert(canonical)
    }

    fn keep(&mut self, file: PathBuf) {
        if !self.real_paths.kept(&file) {
            self.files.push(file);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{LinkPass, RealPathPass, SourcePass};
    use crate::cli::source_files::linked_folder::LinkedFolder;

    #[test]
    fn a_link_to_a_folder_entered_by_its_real_path_is_not_entered() {
        let linked = LinkedFolder::new();
        let mut real_paths = RealPathPass::inside(None);
        real_paths.record_entry(&linked.folder(), linked.canonical());
        let mut pass = LinkPass::after(real_paths);
        assert!(!pass.record_entry(&linked.link(), linked.canonical()));
        assert!(pass.record_entry(&linked.folder(), linked.canonical()));
    }
}
