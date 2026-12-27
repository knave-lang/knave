use std::env;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use knave_agree::ParallelMap;

use super::collection_toggles::CollectionToggles;
use super::compiler::BuiltCompiler;
use super::entry_point_check::EntryPointCheck;
use super::measured_run::MeasuredRun;
use super::measurement::Measurement;
use super::output_file::OutputFile;
use super::profile::ProfileReader;
use super::profiled_run::ProfiledRun;
use super::run_outcome::RunOutcome;
use crate::failure::TaskFailure;

pub struct Callgrind {
    compiler: BuiltCompiler,
    entry_point_check: EntryPointCheck,
    profiles: PathBuf,
}

impl Callgrind {
    pub const VALGRIND: &'static str = "valgrind";
    const ALLOCATOR_TUNING: &'static str = "GLIBC_TUNABLES";
    const NO_FASTBINS: &'static str = "glibc.malloc.mxfast=0";
    pub const SEARCH_PATH: &'static str = "PATH";
    const OPTIONS: [&'static str; 7] = [
        "--tool=callgrind",
        "--quiet",
        "--trace-children=no",
        "--cache-sim=no",
        "--compress-strings=no",
        "--compress-pos=no",
        "--dump-instr=no",
    ];

    pub fn new(
        compiler: BuiltCompiler,
        entry_point_check: EntryPointCheck,
        profiles: PathBuf,
    ) -> Self {
        Self {
            compiler,
            entry_point_check,
            profiles,
        }
    }

    pub fn profile_all(&self, runs: &[MeasuredRun]) -> Result<Vec<ProfiledRun>, TaskFailure> {
        ParallelMap::on_every_core()
            .outcomes_in_order(runs, |run| self.profile(run))
            .into_iter()
            .collect()
    }

    fn profile(&self, run: &MeasuredRun) -> Result<ProfiledRun, TaskFailure> {
        let profile = run.profile_within(&self.profiles);
        Self::remove_stale(&profile)?;
        let output = self.run(run, &profile)?;
        let outcome = Self::completed_outcome(run, &output)?;
        let entry_point_check = self.entry_point_check.of_run_that_ended(outcome);
        let text = fs::read_to_string(&profile)
            .map_err(|_| TaskFailure::profile_missing(run, &output.stderr))?;
        let measurement = self.read_profile(run, entry_point_check, &text)?;
        Ok(ProfiledRun {
            outcome,
            measurement,
        })
    }

    fn completed_outcome(run: &MeasuredRun, output: &Output) -> Result<RunOutcome, TaskFailure> {
        match RunOutcome::of(output) {
            RunOutcome::Crashed => {
                Err(TaskFailure::run_crashed(run, output.status, &output.stderr))
            }
            completed => Ok(completed),
        }
    }

    fn read_profile(
        &self,
        run: &MeasuredRun,
        entry_point_check: EntryPointCheck,
        text: &str,
    ) -> Result<Measurement, TaskFailure> {
        ProfileReader::new(&self.compiler.crate_names, entry_point_check, run.command())
            .read(text)
            .map_err(|failure| failure.while_measuring(run))
    }

    fn run(&self, run: &MeasuredRun, profile: &Path) -> Result<Output, TaskFailure> {
        OutputFile::new(profile).create_parent()?;
        self.command(run, profile)
            .output()
            .map_err(TaskFailure::valgrind_missing)
    }

    fn command(&self, run: &MeasuredRun, profile: &Path) -> Command {
        let mut command = Command::new(Self::VALGRIND);
        command
            .env_clear()
            .env(
                Self::SEARCH_PATH,
                env::var_os(Self::SEARCH_PATH).unwrap_or_default(),
            )
            .env(Self::ALLOCATOR_TUNING, Self::NO_FASTBINS)
            .args(Self::OPTIONS)
            .args(CollectionToggles::options())
            .arg(format!("--callgrind-out-file={}", profile.display()))
            .arg(&self.compiler.executable)
            .arg(run.command().name())
            .arg(run.program())
            .current_dir(run.directory())
            .stdout(Stdio::null());
        command
    }

    fn remove_stale(profile: &Path) -> Result<(), TaskFailure> {
        match fs::remove_file(profile) {
            Err(error) if error.kind() != ErrorKind::NotFound => {
                Err(TaskFailure::unwritable(profile, error))
            }
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::ffi::OsStr;
    use std::os::unix::process::ExitStatusExt;
    use std::process::ExitStatus;

    use super::*;
    use crate::bench::measured_command::MeasuredCommand;

    struct CallgrindFixture;

    impl CallgrindFixture {
        const EXECUTABLE: &'static str = "/checkout/target/benchmark/compiler";
        const PROFILES: &'static str = "/profiles";
        const PROGRAM: &'static str = "/checkout/corpus/inventory.knv";
        const PROFILE: &'static str = "/profiles/inventory.callgrind";

        fn arguments_starting_with(prefix: &str) -> Vec<String> {
            Self::arguments(MeasuredCommand::Emit)
                .into_iter()
                .filter(|argument| argument.starts_with(prefix))
                .collect()
        }

        fn arguments(command: MeasuredCommand) -> Vec<String> {
            Self::command(command)
                .get_args()
                .map(|argument| argument.to_string_lossy().into_owned())
                .collect()
        }

        fn command(command: MeasuredCommand) -> Command {
            let run = MeasuredRun::new(command, PathBuf::from(Self::PROGRAM));
            Self::callgrind().command(&run, Path::new(Self::PROFILE))
        }

        fn completed_outcome(raw_wait_status: i32) -> Result<RunOutcome, TaskFailure> {
            let run = MeasuredRun::new(MeasuredCommand::Emit, PathBuf::from(Self::PROGRAM));
            let output = Output {
                status: ExitStatus::from_raw(raw_wait_status),
                stdout: Vec::new(),
                stderr: Vec::new(),
            };
            Callgrind::completed_outcome(&run, &output)
        }

        fn callgrind() -> Callgrind {
            let compiler = BuiltCompiler {
                executable: PathBuf::from(Self::EXECUTABLE),
                crate_names: BTreeSet::new(),
            };
            Callgrind::new(
                compiler,
                EntryPointCheck::Enforced,
                PathBuf::from(Self::PROFILES),
            )
        }
    }

    #[test]
    fn only_a_crashed_run_is_a_failure() {
        const EXITED_WITH_PANIC: i32 = 101 << 8;
        assert_eq!(
            CallgrindFixture::completed_outcome(0).ok(),
            Some(RunOutcome::Accepted)
        );
        assert!(CallgrindFixture::completed_outcome(EXITED_WITH_PANIC).is_err());
    }

    #[test]
    fn turns_off_glibc_fastbins() {
        let command = CallgrindFixture::command(MeasuredCommand::Emit);
        let tuning = command
            .get_envs()
            .find(|(variable, _)| *variable == OsStr::new(Callgrind::ALLOCATOR_TUNING))
            .and_then(|(_, value)| value);
        assert_eq!(tuning, Some(OsStr::new("glibc.malloc.mxfast=0")));
    }

    #[test]
    fn toggles_collection_only_at_each_thread_s_entry_and_rust_s_allocator() {
        assert_eq!(
            CallgrindFixture::arguments_starting_with("--toggle-collect="),
            [
                "--toggle-collect=std::sys::backtrace::__rust_begin_short_backtrace",
                "--toggle-collect=__rustc::__rust_*",
            ]
        );
    }

    #[test]
    fn ends_with_the_command_of_the_run_on_its_program() {
        for command in MeasuredCommand::ALL {
            let arguments = CallgrindFixture::arguments(command);
            assert!(
                arguments.ends_with(&[
                    CallgrindFixture::EXECUTABLE.to_string(),
                    command.name().to_string(),
                    CallgrindFixture::PROGRAM.to_string(),
                ]),
                "{arguments:?}"
            );
        }
    }

    #[test]
    fn leaves_collection_off_at_the_start_of_each_thread() {
        assert_eq!(
            CallgrindFixture::arguments_starting_with("--collect-atstart"),
            Vec::<String>::new()
        );
    }
}
