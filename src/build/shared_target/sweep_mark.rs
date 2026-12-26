use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::last_change::LastChange;
use super::profile_directory::ProfileDirectory;
use super::program_name::ProgramName;
use super::shared_path::SharedPath;

pub struct SweepMark {
    file: PathBuf,
}

impl SweepMark {
    const FILE_NAME: &str = ".swept";

    pub fn in_folder(records: &Path) -> Self {
        Self {
            file: records.join(Self::FILE_NAME),
        }
    }

    pub fn covers(&self, profiles: &[ProfileDirectory], abandoned: &BTreeSet<ProgramName>) -> bool {
        self.written().is_some_and(|written| {
            self.names_all(abandoned)
                && profiles
                    .iter()
                    .filter_map(LastChange::of)
                    .all(|change| change <= written)
        })
    }

    pub fn write(&self, abandoned: &BTreeSet<ProgramName>) {
        let names: Vec<String> = abandoned.iter().map(ProgramName::to_string).collect();
        fs::write(&self.file, names.join("\n")).ok();
    }

    fn written(&self) -> Option<SystemTime> {
        SharedPath::modified(&self.file)
    }

    fn names_all(&self, programs: &BTreeSet<ProgramName>) -> bool {
        let text = fs::read_to_string(&self.file).unwrap_or_default();
        let named: BTreeSet<ProgramName> = text.lines().filter_map(ProgramName::parse).collect();
        programs.is_subset(&named)
    }
}
