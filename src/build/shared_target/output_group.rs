use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub struct OutputGroup {
    paths: Vec<PathBuf>,
    bytes: u64,
    written: SystemTime,
}

impl Default for OutputGroup {
    fn default() -> Self {
        Self {
            paths: Vec::new(),
            bytes: 0,
            written: SystemTime::UNIX_EPOCH,
        }
    }
}

impl OutputGroup {
    pub fn add_whole(&mut self, path: PathBuf) {
        self.measure(&path);
        self.paths.push(path);
    }

    pub fn add_unmeasured(&mut self, path: PathBuf) {
        self.note_time(&path);
        self.paths.push(path);
    }

    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    pub fn is_older_than(&self, age: Duration) -> bool {
        SystemTime::now()
            .duration_since(self.written)
            .is_ok_and(|elapsed| elapsed > age)
    }

    pub fn remove(&self) {
        for path in &self.paths {
            if path.is_dir() {
                fs::remove_dir_all(path).ok();
            } else {
                fs::remove_file(path).ok();
            }
        }
    }

    fn measure(&mut self, path: &Path) {
        let Some(metadata) = self.note_time(path) else {
            return;
        };
        if !metadata.is_dir() {
            self.bytes += metadata.len();
            return;
        }
        for entry in fs::read_dir(path).into_iter().flatten().flatten() {
            self.measure(&entry.path());
        }
    }

    fn note_time(&mut self, path: &Path) -> Option<Metadata> {
        let metadata = fs::symlink_metadata(path).ok()?;
        if let Ok(modified) = metadata.modified() {
            self.written = self.written.max(modified);
        }
        Some(metadata)
    }
}
