use std::fs;
use std::process::{Command, Output, Stdio};

use super::child_input::ChildInput;
use super::scratch_folder::ScratchFolder;

pub struct ExampleFolder {
    folder: ScratchFolder,
}

pub struct ExampleFile {
    pub path: String,
    pub text: String,
}

impl ExampleFolder {
    const COMPILER: &str = env!("CARGO_BIN_EXE_knave");
    const PLAIN_OUTPUT: [&str; 2] = ["--color", "never"];
    const CACHE_HOME_VARIABLE: &str = "XDG_CACHE_HOME";
    const CACHE_FOLDER: &str = ".cache";

    pub fn holding<'f>(files: impl IntoIterator<Item = &'f ExampleFile>) -> Self {
        let folder = Self {
            folder: ScratchFolder::named("example"),
        };
        for file in files {
            folder.write(file);
        }
        folder
    }

    pub fn run(&self, command: &[String], input: &str) -> Output {
        let mut child = Command::new(Self::COMPILER)
            .args(Self::PLAIN_OUTPUT)
            .args(command)
            .current_dir(self.folder.path())
            .env(
                Self::CACHE_HOME_VARIABLE,
                self.folder.path().join(Self::CACHE_FOLDER),
            )
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the compiler starts");
        ChildInput::taken_from(&mut child).offer(input.as_bytes());
        child.wait_with_output().expect("the compiler finishes")
    }

    pub fn contents(&self, path: &str) -> Option<String> {
        fs::read_to_string(self.folder.path().join(path)).ok()
    }

    pub fn text_of(&self, file: &ExampleFile) -> String {
        fs::read_to_string(self.folder.path().join(&file.path))
            .expect("the example file is readable")
    }

    fn write(&self, file: &ExampleFile) {
        let path = self.folder.path().join(&file.path);
        fs::create_dir_all(path.parent().expect("a file lies in a folder"))
            .expect("the example folder is writable");
        fs::write(path, &file.text).expect("the example file is writable");
    }
}

#[cfg(test)]
mod input_tests {
    use super::ExampleFolder;

    const PIPE_OVERFLOWING_INPUT_BYTES: usize = 1 << 20;
    const USAGE_ERROR: i32 = 2;

    #[test]
    fn a_command_that_exits_before_reading_its_input_keeps_its_outcome() {
        let unread = " ".repeat(PIPE_OVERFLOWING_INPUT_BYTES);
        let command = ["fmt", "-", "done.knv"].map(String::from);
        let output = ExampleFolder::holding([]).run(&command, &unread);
        assert_eq!(output.status.code(), Some(USAGE_ERROR));
    }
}
