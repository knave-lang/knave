use std::io::{self, Read};
use std::os::unix::process::ExitStatusExt;
use std::process::{Child, Command, ExitStatus, Stdio};

use knave_expand::diagnostic::DiagnosticCode;

use super::process_usage::ProcessUsage;
use crate::failure::TaskFailure;

pub struct FinishedProcess {
    description: String,
    usage: ProcessUsage,
    status: ExitStatus,
    stderr: String,
}

impl FinishedProcess {
    pub fn run(mut command: Command) -> Result<Self, TaskFailure> {
        let description = format!("{command:?}");
        Self::spawn_and_wait(&mut command, &description)
            .map_err(|error| TaskFailure::new(format!("cannot measure `{description}`: {error}")))
    }

    fn spawn_and_wait(command: &mut Command, description: &str) -> io::Result<Self> {
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()?;
        let stderr = Self::read_stderr(&mut child)?;
        let (status, usage) = Self::wait_with_usage(&child)?;
        Ok(Self {
            description: description.to_string(),
            usage,
            status,
            stderr,
        })
    }

    fn read_stderr(child: &mut Child) -> io::Result<String> {
        let mut stderr = Vec::new();
        if let Some(pipe) = &mut child.stderr {
            pipe.read_to_end(&mut stderr)?;
        }
        Ok(String::from_utf8_lossy(&stderr).into_owned())
    }

    fn wait_with_usage(child: &Child) -> io::Result<(ExitStatus, ProcessUsage)> {
        let process = libc::pid_t::try_from(child.id()).map_err(io::Error::other)?;
        let mut status = 0;
        let mut usage = unsafe { std::mem::zeroed::<libc::rusage>() };
        match unsafe { libc::wait4(process, &mut status, 0, &mut usage) } {
            -1 => Err(io::Error::last_os_error()),
            _ => Ok((ExitStatus::from_raw(status), usage.into())),
        }
    }

    pub fn into_usage(self) -> Result<ProcessUsage, TaskFailure> {
        self.require_success()?;
        Ok(self.usage)
    }

    pub fn into_stderr(self) -> Result<String, TaskFailure> {
        self.require_success()?;
        Ok(self.stderr)
    }

    pub fn reports(&self, code: &DiagnosticCode) -> bool {
        self.stderr.contains(&format!("error[{}]", code.as_str()))
    }

    fn require_success(&self) -> Result<(), TaskFailure> {
        match self.status.success() {
            true => Ok(()),
            false => Err(TaskFailure::new(format!(
                "`{}` ended with {}\n{}",
                self.description, self.status, self.stderr
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct ShellCommand;

    impl ShellCommand {
        const BUSY_LOOP: &str = "i=0; while [ $i -lt 100000 ]; do i=$((i+1)); done";

        fn finished(script: &str) -> FinishedProcess {
            let mut command = Command::new("sh");
            command.args(["-c", script]);
            FinishedProcess::run(command).unwrap()
        }
    }

    #[test]
    fn measures_the_cpu_and_the_memory_of_a_process() {
        let usage = ShellCommand::finished(ShellCommand::BUSY_LOOP)
            .into_usage()
            .unwrap();
        assert!(usage.cpu_milliseconds() > 1.0, "{usage:?}");
        assert!(usage.largest_process_kilobytes() > 0, "{usage:?}");
    }

    #[test]
    fn counts_the_cpu_of_a_child_of_the_process() {
        let nested = format!("sh -c '{}'; exit 0", ShellCommand::BUSY_LOOP);
        let usage = ShellCommand::finished(&nested).into_usage().unwrap();
        assert!(usage.cpu_milliseconds() > 1.0, "{usage:?}");
    }

    #[test]
    fn a_failed_process_gives_its_status_and_its_standard_error() {
        for failure in [
            ShellCommand::finished("echo no rustc >&2; exit 3")
                .into_usage()
                .unwrap_err(),
            ShellCommand::finished("echo no rustc >&2; exit 3")
                .into_stderr()
                .unwrap_err(),
        ] {
            let message = failure.to_string();
            assert!(message.contains("exit status: 3\nno rustc"), "{message}");
        }
    }

    #[test]
    fn knows_the_code_of_a_reported_error() {
        let refused = ShellCommand::finished("echo 'error[L0607]: no native `vec`' >&2; exit 1");
        assert!(refused.reports(&DiagnosticCode::UNINTERPRETED_FORM));
        assert!(!refused.reports(&DiagnosticCode::MALFORMED_FORM));
    }

    #[test]
    fn a_missing_program_fails_by_name() {
        let failure = FinishedProcess::run(Command::new("no-such-front-end"))
            .err()
            .unwrap();
        assert!(failure.to_string().contains("no-such-front-end"));
    }
}
