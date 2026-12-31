use std::path::{Path, PathBuf};

pub trait SourcePass {
    fn record_entry(&mut self, folder: &Path, canonical: PathBuf) -> bool;

    fn keep(&mut self, file: PathBuf);
}
