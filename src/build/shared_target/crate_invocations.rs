use std::fs;
use std::path::Path;
use std::time::SystemTime;

use super::output_name::OutputName;
use super::profile_directory::ProfileDirectory;

pub struct CrateInvocations {
    invocations: Vec<CrateInvocation>,
}

struct CrateInvocation {
    crate_name: String,
    started: SystemTime,
    unit: String,
}

impl CrateInvocations {
    const START_MARK: &str = "invoked.timestamp";
    const CRATE_FILE_PREFIXES: [&str; 2] = ["dep-lib-", "dep-build-script-"];

    pub fn of(profile: &ProfileDirectory) -> Self {
        let fingerprints = profile.fingerprints();
        Self {
            invocations: fingerprints
                .iter()
                .filter_map(|fingerprint| Self::read(fingerprint))
                .collect(),
        }
    }

    pub fn writer_of(&self, incremental_data: &Path) -> Option<&str> {
        let written = Self::modified(incremental_data)?;
        let folder = ProfileDirectory::file_name(incremental_data);
        let (crate_name, _) = folder.rsplit_once('-')?;
        self.invocations
            .iter()
            .filter(|invocation| invocation.crate_name == crate_name)
            .filter(|invocation| invocation.started <= written)
            .max_by_key(|invocation| invocation.started)
            .map(|invocation| invocation.unit.as_str())
    }

    fn read(fingerprint: &Path) -> Option<CrateInvocation> {
        let folder = ProfileDirectory::file_name(fingerprint);
        Some(CrateInvocation {
            crate_name: Self::crate_name(fingerprint)?,
            started: Self::modified(&fingerprint.join(Self::START_MARK))?,
            unit: OutputName::parse(&folder)?.unit().to_string(),
        })
    }

    fn crate_name(fingerprint: &Path) -> Option<String> {
        ProfileDirectory::entries(fingerprint)
            .iter()
            .map(|path| ProfileDirectory::file_name(path))
            .find_map(|file| {
                Self::CRATE_FILE_PREFIXES
                    .iter()
                    .find_map(|prefix| file.strip_prefix(prefix))
                    .map(|target| target.replace('-', "_"))
            })
    }

    fn modified(path: &Path) -> Option<SystemTime> {
        fs::metadata(path).ok()?.modified().ok()
    }
}
