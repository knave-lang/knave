use std::ffi::OsStr;
use std::fs;
use std::path::PathBuf;
use std::time::SystemTime;

use super::incremental_data::IncrementalData;
use super::profile_directory::ProfileDirectory;

pub struct LastChange;

impl LastChange {
    const EXTENSION_REWRITTEN_BY_EACH_BUILD: &str = "d";

    pub fn of(profile: &ProfileDirectory) -> Option<SystemTime> {
        ProfileDirectory::FINGERPRINTS_THEN_OUTPUT
            .iter()
            .map(|directory| profile.path().join(directory))
            .chain([IncrementalData::directory_in(profile.path())])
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
