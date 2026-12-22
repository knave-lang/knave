use std::path::{Path, PathBuf};

use rustc_hash::FxHashSet;

use super::source_pass::SourcePass;

pub struct RealPathPass {
    entered: FxHashSet<PathBuf>,
    files: FxHashSet<PathBuf>,
}

impl RealPathPass {
    pub fn inside(canonical_root: Option<PathBuf>) -> Self {
        Self {
            entered: canonical_root.into_iter().collect(),
            files: FxHashSet::default(),
        }
    }

    pub fn entered(&self, canonical: &Path) -> bool {
        self.entered.contains(canonical)
    }

    pub fn kept(&self, file: &Path) -> bool {
        self.files.contains(file)
    }

    pub fn into_sorted_files(self) -> Vec<PathBuf> {
        let mut files: Vec<PathBuf> = self.files.into_iter().collect();
        files.sort();
        files
    }
}

impl SourcePass for RealPathPass {
    fn record_entry(&mut self, folder: &Path, canonical: PathBuf) -> bool {
        !folder.is_symlink() && self.entered.insert(canonical)
    }

    fn keep(&mut self, file: PathBuf) {
        if !file.is_symlink() {
            self.files.insert(file);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{RealPathPass, SourcePass};
    use crate::cli::source_files::linked_folder::LinkedFolder;

    #[test]
    fn a_folder_link_leaves_its_target_to_be_entered_by_its_real_path() {
        let linked = LinkedFolder::new();
        let mut pass = RealPathPass::inside(None);
        assert!(!pass.record_entry(&linked.link(), linked.canonical()));
        assert!(pass.record_entry(&linked.folder(), linked.canonical()));
    }
}
