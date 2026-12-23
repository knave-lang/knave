use std::ffi::OsStr;
use std::fs;
use std::path::PathBuf;
use std::time::SystemTime;

use super::profile_directory::ProfileDirectory;

pub struct LastChange;

impl LastChange {
    const DIRECTORIES: [&[&str]; 2] = [
        &ProfileDirectory::FINGERPRINTS_THEN_OUTPUT,
        &[ProfileDirectory::INCREMENTAL_DATA],
    ];
    const EXTENSION_REWRITTEN_BY_EACH_BUILD: &str = "d";

    pub fn of(profile: &ProfileDirectory) -> Option<SystemTime> {
        Self::DIRECTORIES
            .concat()
            .into_iter()
            .map(|directory| profile.path().join(directory))
            .chain(Self::programs(profile))
            .filter_map(|path| fs::metadata(path).ok()?.modified().ok())
            .max()
    }

    fn programs(profile: &ProfileDirectory) -> Vec<PathBuf> {
        let rewritten = OsStr::new(Self::EXTENSION_REWRITTEN_BY_EACH_BUILD);
        let mut files = profile.copied_files();
        files.retain(|path| path.extension() != Some(rewritten));
        files
    }
}
