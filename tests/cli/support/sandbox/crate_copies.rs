use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use std::{fs, thread};

use knave::language::Language;

use super::Sandbox;
use crate::support::outcome::Outcome;

impl Sandbox {
    pub const INCREMENTAL_VARIABLE: &str = "CARGO_INCREMENTAL";
    const COMPILER_WRAPPER_VARIABLE: &str = "RUSTC_WRAPPER";
    const LOCK_IS_HELD: &str = "lock-is-held";
    const LOCK_IS_RELEASED: &str = "lock-is-released";
    pub const ONLY_A_C_LIBRARY: &str = r#"["cdylib"]"#;
    const PROFILES: [(&str, &[&str]); 2] =
        [("debug", &["build"]), ("release", &["build", "--release"])];
    pub const WAITING_CARGO: &str = r#"#!/bin/sh
echo "    Blocking waiting for file lock on build directory" >&2
exit 101
"#;

    pub fn with_loose_crate_programs(test_name: &str) -> Self {
        let answer = "(def answer\n  (rust \"answer::answer()\" (fn () i64)))\n\n";
        Self::admitted(test_name)
            .with_fixture_tree("crates")
            .with_file(
                "app/scratch/answer.knv",
                &format!("{answer}(defn main () (println (answer)))\n"),
            )
            .with_file(
                "app/scratch/next.knv",
                &format!("{answer}(defn main () (println (+ (answer) 1)))\n"),
            )
            .with_file(
                "app/scratch/dangling.knv",
                "(defstruct person :name string)\n\n\
                 (def name-of (rust \"{0}.name.as_str()\" (fn ((ref person)) str)))\n\n\
                 (defn dangling-name ()\n  (let (someone (->person (str \"Ada\")))\n    (name-of someone)))\n\n\
                 (defn main () (println (dangling-name)))\n",
            )
    }

    pub fn assert_a_build_that_waits_records_only_its_own_output(self, crate_types: &str) {
        for copy in ["other", "live"] {
            self.copy_the_crates_as(copy, crate_types);
        }
        let mut other = self.start_build_that_holds_the_lock("other");
        let mut live = self
            .build_of_a_copy_of_the_crates("live", &["build"], &[])
            .stderr(Stdio::piped())
            .spawn()
            .expect("the compiler starts");
        let stderr = live.stderr.take().expect("the standard error is piped");
        let mut stderr = BufReader::new(stderr);
        let mut note = String::new();
        stderr.read_line(&mut note).expect("the note is readable");
        assert!(note.contains("waiting for another build in"), "{note}");
        self.release_the_lock();
        for build in [&mut other, &mut live] {
            assert!(build.wait().expect("the build ends").success());
        }
        let recorded = self.recorded_output("live");
        fs::remove_dir_all(self.shared_target()).expect("the sandbox removes directories");
        self.build_in_a_copy_of_the_crates("live")
            .assert_exit_code(0);
        assert_eq!(recorded, self.recorded_output("live"), "{crate_types}");
    }

    fn start_build_that_holds_the_lock(&self, copy: &str) -> Child {
        let script = format!(
            "fn main() {{ std::fs::write({:?}, \"\").unwrap(); for _ in 0..12_000 {{ if std::path::Path::new({:?}).exists() {{ break; }} std::thread::sleep(std::time::Duration::from_millis(5)); }} }}",
            self.directory.join(Self::LOCK_IS_HELD),
            self.directory.join(Self::LOCK_IS_RELEASED),
        );
        fs::write(self.directory.join(copy).join("answer/build.rs"), script)
            .expect("the sandbox accepts files");
        let build = self
            .build_of_a_copy_of_the_crates(copy, &["build"], &[])
            .spawn()
            .expect("the compiler starts");
        let give_up = Instant::now() + Duration::from_secs(120);
        while !self.directory.join(Self::LOCK_IS_HELD).exists() {
            assert!(Instant::now() < give_up, "the build script never runs");
            thread::sleep(Duration::from_millis(5));
        }
        build
    }

    fn release_the_lock(&self) {
        fs::write(self.directory.join(Self::LOCK_IS_RELEASED), "")
            .expect("the sandbox accepts files");
    }

    pub fn assert_release_data_lives_as_long_as_its_project(self, environment: &[(&str, &Path)]) {
        let build = |copy| {
            self.build_in_a_copy_of_the_crates_with(copy, &["build", "--release"], environment)
                .assert_exit_code(0);
        };
        let program_data = || {
            let mut names = self.shared_names("release/incremental");
            names.retain(|name| name.starts_with("app_"));
            names
        };
        build("first-copy");
        let first_data = program_data();
        assert_eq!(first_data.len(), 1, "{first_data:?}");
        Self::age(&self.shared_target().join("release/incremental"), 1);
        build("first-copy");
        assert_eq!(program_data(), first_data);
        self.delete_directory("first-copy");
        build("second-copy");
        let second_data = program_data();
        assert_eq!(second_data.len(), 1, "{second_data:?}");
        assert_ne!(second_data, first_data);
    }

    pub fn assert_deleted_copies_leave_the_crates_of_a_live_project(crate_types: &str) {
        for (profile, arguments) in Self::PROFILES {
            let sandbox = Self::admitted(&format!("crate_types_{profile}_{}", crate_types.len()));
            sandbox.copy_the_crates_as("live", crate_types);
            sandbox.build_a_copy_with("live", arguments);
            let [data, units] = sandbox.crate_data_and_units(profile);
            assert_eq!([data.len(), units.len()], [1, 1], "{data:?} {units:?}");
            for copy in ["first-copy", "second-copy"] {
                sandbox.copy_the_crates_as(copy, crate_types);
                sandbox.build_a_copy_with(copy, arguments);
                sandbox.delete_directory(copy);
            }
            Self::age(&sandbox.shared_target(), 1);
            sandbox.build_a_copy_with("live", arguments);
            let [kept_data, kept_units] = sandbox.crate_data_and_units(profile);
            assert_eq!(kept_data, data, "{crate_types}");
            assert!(kept_units.contains(&units[0]), "{crate_types}");
            let swept = sandbox.sweep_time();
            let crates = sandbox.built_crates(profile);
            sandbox.build_a_copy_with("live", arguments);
            assert_eq!(sandbox.built_crates(profile), crates, "{crate_types}");
            assert_eq!(sandbox.sweep_time(), swept, "{crate_types}");
        }
    }

    pub fn copy_the_crates_as(&self, copy: &str, crate_types: &str) {
        let directory = self.directory.join(copy);
        Self::copy_tree(&Path::new(Self::FIXTURES).join("crates"), &directory);
        let manifest = directory.join("answer/Cargo.toml");
        let text = fs::read_to_string(&manifest).expect("the sandbox reads files");
        let library = format!("[lib]\ncrate-type = {crate_types}\n");
        fs::write(manifest, text.replace("[lib]\n", &library)).expect("the sandbox accepts files");
        if crate_types == Self::ONLY_A_C_LIBRARY {
            let main = directory.join("app/src").join(Language::file_name("main"));
            fs::write(main, "(defn main () (println 42))\n").expect("the sandbox accepts files");
        }
    }

    pub fn build_a_copy_with(&self, copy: &str, arguments: &[&str]) {
        let environment = [("CARGO_PROFILE_RELEASE_INCREMENTAL", Path::new("true"))];
        self.build_in_a_copy_of_the_crates_with(copy, arguments, &environment)
            .assert_exit_code(0);
    }

    pub fn build_in_a_copy_of_app(&self, copy: &str) -> Outcome {
        Self::copy_tree(&self.directory.join("app"), &self.directory.join(copy));
        let mut command = self.command(Path::new(Self::COMPILER), &["build"]);
        command
            .current_dir(self.directory.join(copy))
            .env_remove(Self::INCREMENTAL_VARIABLE);
        Outcome::of(&mut command)
    }

    pub fn build_in_a_copy_of_the_crates(&self, copy: &str) -> Outcome {
        self.build_in_a_copy_of_the_crates_with(copy, &["build"], &[])
    }

    pub fn build_in_a_copy_of_the_crates_with(
        &self,
        copy: &str,
        arguments: &[&str],
        environment: &[(&str, &Path)],
    ) -> Outcome {
        Outcome::of(&mut self.build_of_a_copy_of_the_crates(copy, arguments, environment))
    }

    fn build_of_a_copy_of_the_crates(
        &self,
        copy: &str,
        arguments: &[&str],
        environment: &[(&str, &Path)],
    ) -> Command {
        let directory = self.directory.join(copy);
        if !directory.exists() {
            Self::copy_tree(&Path::new(Self::FIXTURES).join("crates"), &directory);
        }
        let mut command = self.command(Path::new(Self::COMPILER), arguments);
        command
            .current_dir(directory.join("app"))
            .env_remove(Self::INCREMENTAL_VARIABLE)
            .env_remove(Self::COMPILER_WRAPPER_VARIABLE)
            .envs(environment.iter().copied());
        command
    }
}
