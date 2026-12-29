use std::fs;
use std::path::Path;
use std::process::Command;

use knave::language::Language;

use super::Sandbox;
use crate::support::created_project_files::{EVERY_OWNED_FILE, OUTDATED_LINE, READ_VERSION_SCRIPT};
use crate::support::outcome::Outcome;
use crate::support::versions::EARLIER_VERSION;

const VERSION_MASK: &str = "<version>";

impl Sandbox {
    const GIT_CEILING_VARIABLE: &str = "GIT_CEILING_DIRECTORIES";

    pub fn has_git_repository(&self, directory: &str) -> bool {
        self.directory
            .join(directory)
            .join(Self::GIT_FOLDER)
            .is_dir()
    }

    pub fn run_version_step(&self, project: &str) -> (bool, String, String) {
        let environment = self.directory.join("github-environment");
        fs::write(&environment, "").expect("the sandbox accepts files");
        let output = Command::new("bash")
            .arg(READ_VERSION_SCRIPT)
            .env("GITHUB_ENV", &environment)
            .current_dir(self.directory.join(project))
            .output()
            .expect("bash runs");
        let exported = fs::read_to_string(&environment).expect("the environment file is readable");
        let printed = String::from_utf8_lossy(&output.stdout).into_owned();
        (output.status.success(), exported, printed)
    }

    pub fn with_outdated_project(test_name: &str, skipped: &[&str]) -> Self {
        let sandbox = Self::admitted(test_name);
        let arguments = [&["new", "demo-app"], skipped].concat();
        sandbox.compiler(&arguments).assert_silent_success();
        let written_files: Vec<String> = EVERY_OWNED_FILE
            .into_iter()
            .map(|path| format!("demo-app/{path}"))
            .filter(|path| sandbox.directory.join(path).exists())
            .collect();
        written_files
            .into_iter()
            .fold(sandbox, |sandbox, path| {
                let outdated = format!("{}{OUTDATED_LINE}", sandbox.contents(&path));
                sandbox.with_file(&path, &outdated)
            })
            .with_file("demo-app/project.knv", "(defproject demo-app)\n")
            .committed("demo-app")
    }

    pub fn with_committed_project(test_name: &str) -> Self {
        let sandbox = Self::admitted(test_name);
        sandbox
            .compiler(&["new", "demo-app"])
            .assert_silent_success();
        sandbox.committed("demo-app")
    }

    pub fn committed(self, directory: &str) -> Self {
        self.git(directory, &["init", "--quiet"]);
        self.git(directory, &["add", "--all"]);
        self.git(directory, &["commit", "--quiet", "--message", "Fixture"]);
        self
    }

    pub fn with_recorded_version(test_name: &str, version: &str) -> Self {
        let sandbox = Self::admitted(test_name);
        sandbox
            .compiler(&["new", "demo-app"])
            .assert_silent_success();
        let project = format!("(defproject demo-app :knave \"{version}\")\n");
        sandbox
            .committed("demo-app")
            .with_file("demo-app/project.knv", &project)
    }

    pub fn with_library_project(test_name: &str, library_project: &str) -> Self {
        Self::admitted(test_name)
            .with_file(
                &format!("app/{}", Language::project_file_name()),
                "(defproject app (libraries (lib1 :path \"../lib1\")))\n",
            )
            .with_file(
                "app/src/main.knv",
                "(defn main ()\n  (println \"hello\"))\n",
            )
            .with_file(
                &format!("lib1/{}", Language::project_file_name()),
                library_project,
            )
            .with_file("lib1/src/lib.knv", "(export help)\n\n(defn help () 1)\n")
    }

    pub fn without_version(text: &str) -> String {
        [env!("CARGO_PKG_VERSION"), EARLIER_VERSION]
            .into_iter()
            .fold(text.to_string(), |text, version| {
                text.replace(version, VERSION_MASK)
            })
    }

    pub fn compiler_outside_git_in(&self, working_directory: &str, arguments: &[&str]) -> Outcome {
        let mut command = self.command(Path::new(Self::COMPILER), arguments);
        command
            .current_dir(self.directory.join(working_directory))
            .env(
                Self::GIT_CEILING_VARIABLE,
                self.directory.parent().expect("the sandbox has a parent"),
            );
        Outcome::of(&mut command)
    }
}
