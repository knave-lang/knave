use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::failure::TaskFailure;

pub struct ProcessProfiles {
    directory: PathBuf,
    program: String,
}

impl ProcessProfiles {
    const EXTENSION: &'static str = "callgrind";
    const PROCESS_ID_PLACEHOLDER: &'static str = "%p";
    const SEPARATOR: char = '.';

    pub fn new(directory: &Path, program: String) -> Self {
        Self {
            directory: directory.to_path_buf(),
            program,
        }
    }

    pub fn output_pattern(&self) -> PathBuf {
        self.path_of(Self::PROCESS_ID_PLACEHOLDER)
    }

    pub fn compiler_profile(&self, compiler_process_id: u32) -> PathBuf {
        self.path_of(&compiler_process_id.to_string())
    }

    pub fn child_profiles(&self, compiler_process_id: u32) -> Result<Vec<PathBuf>, TaskFailure> {
        let compiler = self.compiler_profile(compiler_process_id);
        Ok(self
            .existing()?
            .into_iter()
            .filter(|profile| *profile != compiler)
            .collect())
    }

    pub fn remove_stale(&self) -> Result<(), TaskFailure> {
        self.existing()?.iter().try_for_each(|profile| {
            fs::remove_file(profile).map_err(|error| TaskFailure::unwritable(profile, error))
        })
    }

    fn path_of(&self, process_id: &str) -> PathBuf {
        self.directory
            .join(format!("{}.{process_id}.{}", self.program, Self::EXTENSION))
    }

    fn existing(&self) -> Result<Vec<PathBuf>, TaskFailure> {
        let entries = match fs::read_dir(&self.directory) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            entries => entries.map_err(|error| TaskFailure::unreadable(&self.directory, error))?,
        };
        let mut profiles: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| self.is_profile(path))
            .collect();
        profiles.sort();
        Ok(profiles)
    }

    fn is_profile(&self, path: &Path) -> bool {
        path.file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| self.process_id_in(name))
            .is_some_and(Self::is_process_id_or_absent)
    }

    fn process_id_in<'name>(&self, file_name: &'name str) -> Option<&'name str> {
        file_name
            .strip_prefix(self.program.as_str())?
            .strip_prefix(Self::SEPARATOR)?
            .strip_suffix(Self::EXTENSION)
    }

    fn is_process_id_or_absent(process_id: &str) -> bool {
        process_id.is_empty()
            || process_id
                .strip_suffix(Self::SEPARATOR)
                .is_some_and(|digits| {
                    !digits.is_empty() && digits.chars().all(|digit| digit.is_ascii_digit())
                })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct ProcessProfilesFixture {
        directory: PathBuf,
    }

    impl ProcessProfilesFixture {
        const PROGRAM: &'static str = "inventory";
        const COMPILER_PROCESS_ID: u32 = 4100;

        fn holding(name: &str, files: &[&str]) -> Self {
            let directory = std::env::temp_dir().join(format!(
                "xtask-process-profiles-{}-{name}",
                std::process::id()
            ));
            _ = fs::remove_dir_all(&directory);
            fs::create_dir_all(&directory).unwrap();
            files
                .iter()
                .for_each(|file| fs::write(directory.join(file), "").unwrap());
            Self { directory }
        }

        fn profiles(&self) -> ProcessProfiles {
            ProcessProfiles::new(&self.directory, Self::PROGRAM.to_string())
        }

        fn child_names(&self) -> Vec<String> {
            self.profiles()
                .child_profiles(Self::COMPILER_PROCESS_ID)
                .unwrap()
                .iter()
                .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
                .collect()
        }

        fn remaining_names(&self) -> Vec<String> {
            let mut names: Vec<String> = fs::read_dir(&self.directory)
                .unwrap()
                .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        }
    }

    impl Drop for ProcessProfilesFixture {
        fn drop(&mut self) {
            _ = fs::remove_dir_all(&self.directory);
        }
    }

    #[test]
    fn writes_one_profile_per_process() {
        let fixture = ProcessProfilesFixture::holding("pattern", &[]);
        assert_eq!(
            fixture.profiles().output_pattern(),
            fixture.directory.join("inventory.%p.callgrind")
        );
    }

    #[test]
    fn names_every_profile_of_the_program_but_the_compiler_s_a_child() {
        let fixture = ProcessProfilesFixture::holding(
            "children",
            &[
                "inventory.4100.callgrind",
                "inventory.4107.callgrind",
                "inventory_report.4200.callgrind",
                "inventory.notes.callgrind",
                "inventory..callgrind",
                "inventory.4107.txt",
            ],
        );
        assert_eq!(fixture.child_names(), ["inventory.4107.callgrind"]);
    }

    #[test]
    fn finds_no_child_before_the_first_run() {
        let fixture = ProcessProfilesFixture::holding("absent", &[]);
        let profiles = ProcessProfiles::new(
            &fixture.directory.join("never-created"),
            ProcessProfilesFixture::PROGRAM.to_string(),
        );
        assert_eq!(profiles.child_profiles(1).unwrap(), Vec::<PathBuf>::new());
    }

    #[test]
    fn removes_the_program_s_profiles_of_every_earlier_run() {
        let fixture = ProcessProfilesFixture::holding(
            "stale",
            &[
                "inventory.callgrind",
                "inventory.3900.callgrind",
                "inventory.3907.callgrind",
                "inventory_report.4200.callgrind",
            ],
        );
        fixture.profiles().remove_stale().unwrap();
        assert_eq!(
            fixture.remaining_names(),
            ["inventory_report.4200.callgrind"]
        );
    }
}
