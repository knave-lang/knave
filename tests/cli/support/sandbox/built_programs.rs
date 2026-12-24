use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;

use knave::language::Language;

use super::Sandbox;
use crate::child_input::ChildInput;
use crate::support::outcome::Outcome;
use crate::support::terminal_screen::TerminalScreen;

impl Sandbox {
    const BUILD_PARENT: &str = "target";

    pub fn built_path(program: &str) -> PathBuf {
        Self::build_directory().join(program)
    }

    fn build_directory() -> PathBuf {
        Path::new(Self::BUILD_PARENT).join(Language::NAME)
    }

    pub fn built_program(&self, relative_path: impl AsRef<Path>) -> Outcome {
        Outcome::of(&mut self.command(&self.directory.join(relative_path), &[]))
    }

    pub fn outside_build_path(&self, working_directory: &str, built_path: &str) -> PathBuf {
        let sandbox = fs::canonicalize(&self.directory).expect("the sandbox directory resolves");
        let sandbox_without_root: PathBuf = sandbox
            .components()
            .filter(|component| matches!(component, Component::Normal(_)))
            .collect();
        Path::new(working_directory)
            .join(Self::BUILD_PARENT)
            .join(format!("{}-outside", Language::NAME))
            .join(sandbox_without_root)
            .join(built_path)
    }

    pub fn built_program_read_for_one_line(&self, relative_path: impl AsRef<Path>) -> Outcome {
        let mut child = self
            .command(&self.directory.join(relative_path), &[])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the built program starts");
        let mut first_line = String::new();
        BufReader::new(child.stdout.take().expect("stdout is piped"))
            .read_line(&mut first_line)
            .expect("the program prints a line");
        let output = child
            .wait_with_output()
            .expect("the program finishes after its reader closes");
        Outcome {
            output: Output {
                stdout: first_line.into_bytes(),
                ..output
            },
        }
    }

    pub fn built_program_output_before_its_input(
        &self,
        relative_path: impl AsRef<Path>,
        input: &str,
    ) -> String {
        let mut child = self
            .command(&self.directory.join(relative_path), &[])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("the built program starts");
        let mut stdout = child.stdout.take().expect("stdout is piped");
        let (sender, shown) = mpsc::channel();
        let reader = std::thread::spawn(move || TerminalScreen::forward(&mut stdout, &sender));
        let before_input = shown.recv_timeout(Self::INPUT_PATIENCE).unwrap_or_default();
        ChildInput::taken_from(&mut child).offer(input.as_bytes());
        child.wait().expect("the program finishes");
        reader.join().expect("stdout is read");
        String::from_utf8(before_input).expect("the program prints UTF-8")
    }

    pub fn built_program_reading_its_directory(&self, relative_path: impl AsRef<Path>) -> Outcome {
        let directory = fs::File::open(&self.directory).expect("the sandbox directory opens");
        Outcome::of(
            self.command(&self.directory.join(relative_path), &[])
                .stdin(Stdio::from(directory)),
        )
    }

    pub fn compared_run(
        &self,
        scenario: &str,
        profile: Option<&str>,
        with_crate: bool,
    ) -> (i32, String, String) {
        let dependencies = if with_crate {
            " (dependencies (answer :path \"../answer\"))"
        } else {
            ""
        };
        let project = format!("(defproject compare :entry \"src/{scenario}.knv\"{dependencies})\n");
        fs::write(
            self.directory
                .join("compare")
                .join(Language::project_file_name()),
            project,
        )
        .expect("the sandbox accepts files");
        let mut arguments = vec!["build", "-o", "program"];
        arguments.extend(profile);
        self.compiler_in("compare", &arguments).assert_exit_code(0);
        let output = Command::new(self.directory.join("compare/program"))
            .output()
            .expect("the built program starts");
        (
            output.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        )
    }
}
