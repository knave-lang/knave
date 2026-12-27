use std::fs;
use std::path::Path;
use std::time::SystemTime;

pub struct SharedPath;

impl SharedPath {
    pub fn name_of(path: &Path) -> String {
        path.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }

    pub fn modified(path: &Path) -> Option<SystemTime> {
        fs::metadata(path).ok()?.modified().ok()
    }
}
