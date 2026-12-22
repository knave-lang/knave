use std::path::{Path, PathBuf};

pub trait SourcePass {
    fn enters_first(&mut self, folder: &Path, canonical: PathBuf) -> bool;

    fn keep(&mut self, file: PathBuf);
}
