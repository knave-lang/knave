use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;

use super::Sandbox;
use crate::support::keys::Keys;
use crate::support::outcome::Outcome;
use crate::support::terminal_screen::TerminalScreen;

impl Sandbox {
    const TERMINAL_RECORDER: &str = "script";
    const STATE_HOME_VARIABLE: &str = "XDG_STATE_HOME";
    pub const STATE_DIRECTORY: &str = "state";

    pub fn compiler_on_a_terminal(
        &self,
        environment: &[(&str, &str)],
        arguments: &[&str],
    ) -> Outcome {
        let recorded = Self::recorded_arguments(arguments);
        let recorded: Vec<&str> = recorded.iter().map(String::as_str).collect();
        Outcome::of(&mut self.color_command(
            Path::new(Self::TERMINAL_RECORDER),
            environment,
            &recorded,
        ))
    }

    pub fn compiler_on_a_terminal_reading(
        &self,
        typed: &[Keys],
        environment: &[(&str, &str)],
        arguments: &[&str],
    ) -> Outcome {
        let recorded = Self::recorded_arguments(arguments);
        let recorded: Vec<&str> = recorded.iter().map(String::as_str).collect();
        let state = self.directory.join(Self::STATE_DIRECTORY);
        let state = state.to_str().expect("the sandbox path is UTF-8");
        let environment: Vec<(&str, &str)> = [(Self::STATE_HOME_VARIABLE, state)]
            .into_iter()
            .chain(environment.iter().copied())
            .collect();
        let mut command =
            self.color_command(Path::new(Self::TERMINAL_RECORDER), &environment, &recorded);
        Self::typing_until_the_end(&mut command, typed)
    }

    fn typing_until_the_end(command: &mut Command, typed: &[Keys]) -> Outcome {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the terminal recorder starts");
        let mut keyboard = child.stdin.take().expect("stdin is piped");
        let mut stdout = child.stdout.take().expect("stdout is piped");
        let mut stderr = child.stderr.take().expect("stderr is piped");
        let (stdout, stderr, status) = std::thread::scope(|scope| {
            let (sender, updates) = mpsc::channel();
            let stdout = scope.spawn(move || TerminalScreen::forward(&mut stdout, &sender));
            let stderr = scope.spawn(move || Self::read_all(&mut stderr));
            let mut screen = TerminalScreen::new(updates);
            for keys in typed {
                if let Err(missing) = screen.type_keys(keys, &mut keyboard) {
                    child.kill().ok();
                    panic!("{missing}");
                }
            }
            let status = child.wait().expect("the terminal recorder finishes");
            (
                stdout.join().expect("stdout is read"),
                stderr.join().expect("stderr is read"),
                status,
            )
        });
        drop(keyboard);
        Outcome {
            output: Output {
                status,
                stdout,
                stderr,
            },
        }
    }

    fn read_all(stream: &mut impl std::io::Read) -> Vec<u8> {
        let mut bytes = Vec::new();
        stream
            .read_to_end(&mut bytes)
            .expect("the stream is readable");
        bytes
    }

    #[cfg(target_os = "linux")]
    fn recorded_arguments(arguments: &[&str]) -> Vec<String> {
        let command_line = Self::compiler_command_line(arguments);
        vec!["-qec".to_string(), command_line, "/dev/null".to_string()]
    }

    #[cfg(target_os = "macos")]
    fn recorded_arguments(arguments: &[&str]) -> Vec<String> {
        let command_line = Self::compiler_command_line(arguments);
        ["-q", "/dev/null", "sh", "-c", &command_line]
            .iter()
            .map(|argument| argument.to_string())
            .collect()
    }

    fn compiler_command_line(arguments: &[&str]) -> String {
        let words: Vec<&str> = [Self::COMPILER].iter().chain(arguments).copied().collect();
        words.join(" ")
    }
}
