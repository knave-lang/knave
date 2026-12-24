use std::path::Path;
use std::time::SystemTime;

use super::directory_entries::DirectoryEntries;
use super::fingerprint_hash::FingerprintHash;
use super::shared_path::SharedPath;

pub struct CompileTime<'f> {
    fingerprint: &'f Path,
    start: SystemTime,
}

impl<'f> CompileTime<'f> {
    const START_MARK: &'static str = "invoked.timestamp";

    pub fn in_fingerprint(fingerprint: &'f Path) -> Option<Self> {
        let start = SharedPath::modified(&fingerprint.join(Self::START_MARK))?;
        Some(Self { fingerprint, start })
    }

    pub fn start(&self) -> SystemTime {
        self.start
    }

    pub fn finish(&self) -> Option<SystemTime> {
        DirectoryEntries::of(self.fingerprint)
            .iter()
            .filter(|file| FingerprintHash::in_file(file).is_some())
            .filter_map(|file| SharedPath::modified(file))
            .max()
    }
}
