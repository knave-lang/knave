use std::fs;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use knave::build::EmittedFormatting;

use super::Sandbox;
use crate::child_input::ChildInput;
use crate::support::outcome::Outcome;

impl Sandbox {
    pub const INPUT_PATIENCE: Duration = Duration::from_secs(10);
    pub const TEMPORARY_DIRECTORY_VARIABLE: &str = "TMPDIR";
    const COLOR_VARIABLES: [&str; 5] = ["NO_COLOR", "CLICOLOR_FORCE", "CLICOLOR", "TERM", "CI"];

    pub fn compiler(&self, arguments: &[&str]) -> Outcome {
        Outcome::of(&mut self.command(Path::new(Self::COMPILER), arguments))
    }

    pub fn compiler_in(&self, working_directory: &str, arguments: &[&str]) -> Outcome {
        let mut command = self.command(Path::new(Self::COMPILER), arguments);
        command.current_dir(self.directory.join(working_directory));
        Outcome::of(&mut command)
    }

    pub fn compiler_reading(&self, input: impl AsRef<[u8]>, arguments: &[&str]) -> Outcome {
        Self::reading(
            &mut self.command(Path::new(Self::COMPILER), arguments),
            input,
        )
    }

    pub fn compiler_reading_in(
        &self,
        working_directory: &str,
        input: impl AsRef<[u8]>,
        arguments: &[&str],
    ) -> Outcome {
        let mut command = self.command(Path::new(Self::COMPILER), arguments);
        command.current_dir(self.directory.join(working_directory));
        Self::reading(&mut command, input)
    }

    fn reading(command: &mut Command, input: impl AsRef<[u8]>) -> Outcome {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the compiler starts");
        ChildInput::taken_from(&mut child).offer(input.as_ref());
        Outcome {
            output: child.wait_with_output().expect("the compiler finishes"),
        }
    }

    pub fn compiler_in_fixture(directory: &str, arguments: &[&str]) -> Outcome {
        let mut command = Command::new(Self::COMPILER);
        command
            .args(arguments)
            .current_dir(Path::new(Self::FIXTURES).join(directory))
            .stdin(Stdio::null());
        Self::isolated(&mut command, &Self::unsandboxed_cache());
        Outcome::of(&mut command)
    }

    pub fn check_fixture(directory: &str) -> Outcome {
        let mut command = Command::new(Self::COMPILER);
        command
            .arg("check")
            .current_dir(Path::new(Self::FIXTURES).join(directory));
        Self::isolated(&mut command, &Self::unsandboxed_cache());
        Outcome::of(&mut command)
    }

    pub fn typed_page(&self, arguments: &[&str]) -> String {
        self.typed_lookup(arguments).assert_exit_code(0).stdout()
    }

    pub fn typed_lookup(&self, arguments: &[&str]) -> Outcome {
        let typed: Vec<&str> = ["doc", "--types"]
            .iter()
            .chain(arguments)
            .copied()
            .collect();
        self.compiler(&typed)
    }

    pub fn compiler_without_programs(
        &self,
        working_directory: &str,
        arguments: &[&str],
    ) -> Outcome {
        let empty = self.directory.join("empty-bin");
        fs::create_dir_all(&empty).expect("the sandbox accepts directories");
        let mut command = self.command(Path::new(Self::COMPILER), arguments);
        command
            .current_dir(self.directory.join(working_directory))
            .env("PATH", empty);
        Outcome::of(&mut command)
    }

    pub fn compiler_with_path(&self, path_directory: &str, arguments: &[&str]) -> Outcome {
        let mut command = self.command(Path::new(Self::COMPILER), arguments);
        command.env("PATH", self.directory.join(path_directory));
        Outcome::of(&mut command)
    }

    pub fn compiler_with_temporary_directory(
        &self,
        directory: &str,
        arguments: &[&str],
    ) -> Outcome {
        let mut command = self.command(Path::new(Self::COMPILER), arguments);
        command.env(
            Self::TEMPORARY_DIRECTORY_VARIABLE,
            self.directory.join(directory),
        );
        Outcome::of(&mut command)
    }

    pub fn compiler_with_rustfmt_time_limit(
        &self,
        time_limit: Duration,
        arguments: &[&str],
    ) -> Outcome {
        self.compiler_with_rustfmt_time_limit_value(&time_limit.as_millis().to_string(), arguments)
    }

    pub fn compiler_with_rustfmt_time_limit_value(
        &self,
        value: &str,
        arguments: &[&str],
    ) -> Outcome {
        let mut command = self.command(Path::new(Self::COMPILER), arguments);
        command.env(EmittedFormatting::time_limit_variable(), value);
        Outcome::of(&mut command)
    }

    pub fn compiler_with_colors(
        &self,
        environment: &[(&str, &str)],
        arguments: &[&str],
    ) -> Outcome {
        Outcome::of(&mut self.color_command(Path::new(Self::COMPILER), environment, arguments))
    }

    pub fn color_command(
        &self,
        program: &Path,
        environment: &[(&str, &str)],
        arguments: &[&str],
    ) -> Command {
        let mut command = self.command(program, arguments);
        for variable in Self::COLOR_VARIABLES {
            command.env_remove(variable);
        }
        command.envs(environment.iter().copied());
        command
    }

    pub fn compiler_blocking_sigabrt(&self, arguments: &[&str]) -> Outcome {
        let mut command = self.command(Path::new(Self::COMPILER), arguments);
        unsafe { command.pre_exec(Self::block_sigabrt) };
        Outcome::of(&mut command)
    }

    fn block_sigabrt() -> std::io::Result<()> {
        unsafe {
            let mut only_sigabrt: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut only_sigabrt);
            libc::sigaddset(&mut only_sigabrt, libc::SIGABRT);
            libc::pthread_sigmask(libc::SIG_BLOCK, &only_sigabrt, std::ptr::null_mut());
        }
        Ok(())
    }

    #[cfg(target_os = "linux")]
    pub fn compiler_on_a_short_stack(&self, arguments: &[&str]) -> Outcome {
        let mut command = self.command(Path::new(Self::COMPILER), arguments);
        unsafe { command.pre_exec(Self::shorten_the_stack) };
        Outcome::of(&mut command)
    }

    #[cfg(target_os = "linux")]
    fn shorten_the_stack() -> std::io::Result<()> {
        const SHORT_STACK_BYTES: libc::rlim_t = 1024 * 1024;
        let short = libc::rlimit {
            rlim_cur: SHORT_STACK_BYTES,
            rlim_max: SHORT_STACK_BYTES,
        };
        match unsafe { libc::setrlimit(libc::RLIMIT_STACK, &short) } {
            0 => Ok(()),
            _ => Err(std::io::Error::last_os_error()),
        }
    }
}
