use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use knave::language::Language;

use super::Sandbox;
use crate::support::outcome::Outcome;

impl Sandbox {
    pub const CARGO_LOCKS: [&str; 3] = [".cargo-lock", ".cargo-build-lock", ".cargo-artifact-lock"];
    const OLD_OUTPUT: [&str; 4] = [
        "app-00000000",
        "deps/app_00000000-0000000000000000",
        ".fingerprint/knave-program-0000000000000000",
        "incremental/app_00000000-3dw4fop5ncnls",
    ];
    pub const BIN_NAME_PREFIX: &str = "name = \"app-";

    pub fn assert_a_user_build_dir_took_the_crates(&self, build_directory: &Path) {
        assert!(build_directory.join("debug/deps").is_dir());
        assert!(!self.shared_target().join("debug/deps").exists());
        let programs: Vec<String> = self
            .shared_names("debug")
            .into_iter()
            .filter(|name| name.starts_with("app-") && !name.ends_with(".d"))
            .collect();
        assert_eq!(programs.len(), 1, "{programs:?}");
    }

    pub fn assert_an_old_dependency_stays(self) {
        let build = || {
            self.compiler_in("app", &["build"]).assert_exit_code(0);
        };
        let fingerprints = || {
            let mut entries: Vec<_> = fs::read_dir(self.shared_target().join("debug/.fingerprint"))
                .expect("the shared target holds fingerprints")
                .map(|entry| {
                    let path = entry.expect("the sandbox lists its entries").path();
                    let written = fs::metadata(&path).and_then(|metadata| metadata.modified());
                    (path, written.expect("the sandbox reads times"))
                })
                .collect();
            entries.sort();
            entries
        };
        Self::age(&self.directory.join("answer"), 60);
        build();
        Self::age(&self.shared_target().join("debug"), 30);
        let built = fingerprints();
        build();
        assert_eq!(fingerprints(), built);
    }

    pub fn assert_a_build_keeps_old_output_in(self, variable: &str) {
        let sandbox = self.with_fixture_tree("crates");
        let own_target = sandbox.directory.join("own-target");
        let old_output = Self::leave_old_output(&own_target);
        let mut command = sandbox.command(Path::new(Self::COMPILER), &["build"]);
        command
            .current_dir(sandbox.directory.join("app"))
            .env(variable, &own_target);
        Outcome::of(&mut command).assert_exit_code(0);
        assert!(own_target.join("debug/deps").is_dir());
        assert!(old_output.iter().all(|path| path.exists()));
    }

    pub fn leave_old_output(target: &Path) -> Vec<PathBuf> {
        let a_month = Duration::from_secs(30 * 24 * 60 * 60);
        fs::create_dir_all(target.join("debug")).expect("the sandbox accepts directories");
        fs::write(target.join("debug/.cargo-lock"), "").expect("the sandbox accepts files");
        Self::OLD_OUTPUT
            .iter()
            .map(|name| {
                let path = target.join("debug").join(name);
                fs::create_dir_all(path.parent().expect("the output has a directory"))
                    .expect("the sandbox accepts directories");
                let file = fs::File::create(&path).expect("the sandbox accepts files");
                file.set_modified(std::time::SystemTime::now() - a_month)
                    .expect("the sandbox sets times");
                path
            })
            .collect()
    }

    pub fn age(path: &Path, days: u64) {
        if path.is_dir() {
            for entry in fs::read_dir(path).expect("the sandbox lists directories") {
                Self::age(&entry.expect("the sandbox lists its entries").path(), days);
            }
        }
        let time = std::time::SystemTime::now() - Duration::from_secs(days * 24 * 60 * 60);
        fs::File::open(path)
            .and_then(|file| file.set_modified(time))
            .expect("the sandbox sets times");
    }

    pub fn grow_the_program_of_newest_build(&self, bytes: u64) {
        let program = self
            .programs_in_the_shared_target()
            .into_iter()
            .map(|file| self.shared_target().join("debug/deps").join(file))
            .max_by_key(|path| {
                fs::metadata(path)
                    .and_then(|metadata| metadata.modified())
                    .expect("the sandbox reads times")
            })
            .expect("the shared target holds a program");
        let sparse =
            fs::File::create(program.with_extension("grown")).expect("the sandbox accepts files");
        sparse
            .set_len(bytes)
            .expect("the sandbox accepts sparse files");
    }

    pub fn programs_in_the_shared_target(&self) -> Vec<String> {
        self.files_under(&format!(
            "{}/{}/target/debug/deps",
            Self::CACHE_DIRECTORY,
            Language::NAME
        ))
        .into_iter()
        .filter(|file| {
            let name = Path::new(file).file_name().unwrap_or_default();
            name.to_string_lossy().starts_with("app_") && !file.ends_with(".d")
        })
        .collect()
    }

    pub fn built_libraries_of(&self, crate_name: &str) -> usize {
        let deps = self.shared_target().join("debug/deps");
        fs::read_dir(deps)
            .expect("the shared target holds the built crates")
            .filter_map(Result::ok)
            .filter(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                name.starts_with(&format!("lib{crate_name}-")) && name.ends_with(".rlib")
            })
            .count()
    }

    pub fn built_crate_files(&self) -> Vec<(PathBuf, std::time::SystemTime)> {
        let crates = self.shared_target().join("debug/deps");
        self.shared_names("debug/deps")
            .into_iter()
            .filter(|name| name.starts_with("libanswer-"))
            .map(|name| {
                let path = crates.join(name);
                let written = fs::metadata(&path).and_then(|metadata| metadata.modified());
                (path, written.expect("the sandbox reads times"))
            })
            .collect()
    }

    pub fn built_crates(&self, profile: &str) -> Vec<(String, std::time::SystemTime)> {
        let fingerprints = format!("{profile}/.fingerprint");
        let mut starts: Vec<_> = self
            .shared_names(&fingerprints)
            .into_iter()
            .map(|name| {
                let mark = self.shared_target().join(&fingerprints).join(&name);
                let started = fs::metadata(mark.join("invoked.timestamp"))
                    .and_then(|metadata| metadata.modified());
                (name, started.expect("the sandbox reads times"))
            })
            .collect();
        starts.sort();
        starts
    }

    pub fn sweep_time(&self) -> std::time::SystemTime {
        let mark = format!("{}-programs/.swept", Language::NAME);
        fs::metadata(self.shared_target().join(mark))
            .and_then(|metadata| metadata.modified())
            .expect("the build marks its sweep")
    }

    pub fn crate_data_and_units(&self, profile: &str) -> [Vec<String>; 2] {
        ["incremental", ".fingerprint"].map(|directory| {
            let mut names = self.shared_names(&format!("{profile}/{directory}"));
            names.retain(|name| name.starts_with("answer-"));
            names.sort();
            names
        })
    }

    pub fn shared_directory_named(&self, parent: &str, prefix: &str) -> PathBuf {
        let mut names = self.shared_names(parent);
        names.retain(|name| name.starts_with(prefix));
        assert_eq!(names.len(), 1, "{names:?}");
        self.shared_target().join(parent).join(&names[0])
    }

    pub fn bytes_of(path: &Path) -> u64 {
        let metadata = fs::symlink_metadata(path).expect("the sandbox reads sizes");
        if !metadata.is_dir() {
            return metadata.len();
        }
        fs::read_dir(path)
            .expect("the sandbox lists directories")
            .map(|entry| Self::bytes_of(&entry.expect("the sandbox lists its entries").path()))
            .sum()
    }

    pub fn recorded_output(&self, copy: &str) -> String {
        let records = format!("{}-programs", Language::NAME);
        let project =
            fs::canonicalize(self.directory.join(copy)).expect("the project directory resolves");
        self.shared_names(&records)
            .iter()
            .map(|name| self.shared_target().join(&records).join(name))
            .filter_map(|path| fs::read_to_string(path).ok())
            .filter_map(|text| {
                let (output, directory) = text.split_once('\n')?;
                Path::new(directory)
                    .starts_with(&project)
                    .then(|| output.to_string())
            })
            .next()
            .expect("the build left a record")
    }

    pub fn shared_names(&self, directory: &str) -> Vec<String> {
        fs::read_dir(self.shared_target().join(directory))
            .into_iter()
            .flatten()
            .map(|entry| entry.expect("the sandbox lists its entries").file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .collect()
    }

    pub fn shared_target(&self) -> PathBuf {
        self.directory
            .join(Self::CACHE_DIRECTORY)
            .join(Language::NAME)
            .join("target")
    }
}
