use std::fs;
use std::io;
use std::path::Path;

use super::file_lock::FileLock;

pub struct CrateLock {
    _lock: FileLock,
}

impl CrateLock {
    const FILE_NAME: &'static str = "build.lock";

    pub fn acquire(directory: &Path, waiting: impl FnOnce()) -> io::Result<Self> {
        fs::create_dir_all(directory)?;
        let lock = FileLock::acquire(&directory.join(Self::FILE_NAME), waiting)?;
        Ok(Self { _lock: lock })
    }

    pub fn is_held(directory: &Path) -> bool {
        matches!(
            FileLock::try_acquire(&directory.join(Self::FILE_NAME)),
            Ok(None)
        )
    }
}
