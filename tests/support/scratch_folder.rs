use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use super::run_folder::RunFolder;

pub struct ScratchFolder {
    path: PathBuf,
}

impl ScratchFolder {
    pub fn named(name: &str) -> Self {
        static NEXT_FOLDER: AtomicUsize = AtomicUsize::new(0);
        let folder = NEXT_FOLDER.fetch_add(1, Ordering::Relaxed);
        let path = RunFolder::of_process()
            .path()
            .join(format!("{name}-{folder}"));
        fs::create_dir(&path).expect("the run folder is writable");
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for ScratchFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}
