use std::fs;
use std::path::PathBuf;

use super::directory_entries::DirectoryEntries;
use super::incremental_data::IncrementalData;
use super::output_name::OutputName;
use super::profile_directory::ProfileDirectory;
use super::shared_path::SharedPath;

pub struct CrateOutput {
    files: Vec<PathBuf>,
}

impl CrateOutput {
    pub fn of(profile: &ProfileDirectory, unit: &str) -> Self {
        let mut paths = profile.output_paths();
        paths.retain(|path| {
            OutputName::parse(&SharedPath::name_of(path)).is_some_and(|name| name.unit() == unit)
        });
        let nested = paths.iter().flat_map(|path| DirectoryEntries::of(path));
        Self {
            files: nested.chain(paths.iter().cloned()).collect(),
        }
    }

    pub fn holds_an_object_of(&self, data: &IncrementalData) -> bool {
        data.object_name().is_some_and(|object| {
            self.files
                .iter()
                .filter_map(|file| fs::read(file).ok())
                .any(|bytes| Self::contains(&bytes, object.as_bytes()))
        })
    }

    fn contains(bytes: &[u8], text: &[u8]) -> bool {
        bytes.windows(text.len()).any(|window| window == text)
    }
}
