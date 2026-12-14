use std::env;
use std::fs;
use std::num::NonZeroUsize;
use std::panic;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use super::collection_toggles::CollectionToggles;
use super::compiler::BuiltCompiler;
use super::measurement::Measurement;
use super::process_profiles::ProcessProfiles;
use super::profile::{EntryPointCheck, ProfileReader};
use super::results::{Counters, ProgramResult};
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
        "--trace-children=yes",
        "--cache-sim=no",
        "--compress-strings=no",
        "--compress-pos=no",
        "--dump-instr=no",
    ];
    pub const FRONT_END_COMMAND: &'static str = "emit";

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

    pub fn measure_all(&self, programs: &[PathBuf]) -> Result<Vec<ProgramResult>, TaskFailure> {
        let next = AtomicUsize::new(0);
        let mut measured: Vec<(usize, Result<ProgramResult, TaskFailure>)> =
            thread::scope(|scope| {
                let workers: Vec<_> = (0..Self::worker_count())
                    .map(|_| scope.spawn(|| self.measure_until_done(programs, &next)))
                    .collect();
                workers
                    .into_iter()
                    .flat_map(|worker| {
                        worker
                            .join()
                            .unwrap_or_else(|panic| panic::resume_unwind(panic))
                    })
                    .collect()
            });
        measured.sort_by_key(|(index, _)| *index);
        measured.into_iter().map(|(_, result)| result).collect()
    }

    fn measure_until_done(
        &self,
        programs: &[PathBuf],
        next: &AtomicUsize,
    ) -> Vec<(usize, Result<ProgramResult, TaskFailure>)> {
        let mut measured = Vec::new();
        loop {
            let index = next.fetch_add(1, Ordering::Relaxed);
            let Some(program) = programs.get(index) else {
                return measured;
            };
            measured.push((index, self.measure(program)));
        }
    }

    fn worker_count() -> usize {
        thread::available_parallelism().map_or(1, NonZeroUsize::get)
    }

    fn measure(&self, program: &Path) -> Result<ProgramResult, TaskFailure> {
        let profiles = ProcessProfiles::new(&self.profiles, Self::name_of(program));
        profiles.remove_stale()?;
        let run = self.run(program, &profiles)?;
        let output = &run.output;
        let measurement = match RunOutcome::of(output.status) {
            RunOutcome::Accepted => Some(self.read_profiles(program, &profiles, &run)?),
            RunOutcome::Rejected => {
                let profile = profiles.compiler_profile(run.process_id);
                Self::require_profile(program, &profile, &output.stderr)?;
                None
            }
            RunOutcome::Crashed => {
                return Err(TaskFailure::run_crashed(
                    program,
                    output.status,
                    &output.stderr,
                ));
            }
        };
        Ok(ProgramResult {
            program: Self::name_of(program),
            measurement,
            counters: Counters::new(),
        })
    }

    fn read_profiles(
        &self,
        program: &Path,
        profiles: &ProcessProfiles,
        run: &CompilerRun,
    ) -> Result<Measurement, TaskFailure> {
        let compiler_profile = fs::read_to_string(profiles.compiler_profile(run.process_id))
            .map_err(|_| TaskFailure::profile_missing(program, &run.output.stderr))?;
        let formatter_profiles = Self::read_all(&profiles.child_profiles(run.process_id)?)?;
        ProfileReader::new(&self.compiler.crate_names, self.entry_point_check)
            .read_with_formatters(&compiler_profile, &formatter_profiles)
            .map_err(|failure| failure.while_measuring(program))
    }

    fn read_all(paths: &[PathBuf]) -> Result<Vec<String>, TaskFailure> {
        paths
            .iter()
            .map(|path| {
                fs::read_to_string(path).map_err(|error| TaskFailure::unreadable(path, error))
            })
            .collect()
    }

    fn require_profile(program: &Path, profile: &Path, stderr: &[u8]) -> Result<(), TaskFailure> {
        match profile.exists() {
            true => Ok(()),
            false => Err(TaskFailure::profile_missing(program, stderr)),
        }
    }

    fn run(&self, program: &Path, profiles: &ProcessProfiles) -> Result<CompilerRun, TaskFailure> {
        fs::create_dir_all(&self.profiles)
            .map_err(|error| TaskFailure::unwritable(&self.profiles, error))?;
        let child = self
            .command(program, &profiles.output_pattern())
            .spawn()
            .map_err(TaskFailure::valgrind_missing)?;
        let process_id = child.id();
        let output = child
            .wait_with_output()
            .map_err(TaskFailure::valgrind_missing)?;
        Ok(CompilerRun { process_id, output })
    }

    fn command(&self, program: &Path, profile_pattern: &Path) -> Command {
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
            .arg(format!(
                "--callgrind-out-file={}",
                profile_pattern.display()
            ))
            .arg(&self.compiler.executable)
            .arg(Self::FRONT_END_COMMAND)
            .arg(program)
            .current_dir(program.parent().unwrap_or(Path::new(".")))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        command
    }

    fn name_of(program: &Path) -> String {
        program
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default()
    }
}

struct CompilerRun {
    process_id: u32,
    output: Output,
}

pub enum RunOutcome {
    Accepted,
    Rejected,
    Crashed,
}

impl RunOutcome {
    const PROGRAM_ERRORS_EXIT_CODE: i32 = 1;

    pub fn of(status: ExitStatus) -> Self {
        match status.code() {
            Some(0) => Self::Accepted,
            Some(Self::PROGRAM_ERRORS_EXIT_CODE) => Self::Rejected,
            _ => Self::Crashed,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::ffi::OsStr;
    use std::os::unix::process::ExitStatusExt;

    use super::*;

    struct CallgrindFixture;

    impl CallgrindFixture {
        const EXECUTABLE: &'static str = "/checkout/target/benchmark/compiler";
        const PROFILES: &'static str = "/profiles";
        const PROGRAM: &'static str = "/checkout/corpus/inventory";
        const PROFILE_PATTERN: &'static str = "/profiles/inventory.%p.callgrind";

        fn arguments_starting_with(prefix: &str) -> Vec<String> {
            Self::arguments()
                .into_iter()
                .filter(|argument| argument.starts_with(prefix))
                .collect()
        }

        fn arguments() -> Vec<String> {
            Self::command()
                .get_args()
                .map(|argument| argument.to_string_lossy().into_owned())
                .collect()
        }

        fn command() -> Command {
            Self::callgrind().command(Path::new(Self::PROGRAM), Path::new(Self::PROFILE_PATTERN))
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
    fn turns_off_glibc_fastbins() {
        let command = CallgrindFixture::command();
        let tuning = command
            .get_envs()
            .find(|(variable, _)| *variable == OsStr::new(Callgrind::ALLOCATOR_TUNING))
            .and_then(|(_, value)| value);
        assert_eq!(tuning, Some(OsStr::new("glibc.malloc.mxfast=0")));
    }

    #[test]
    fn traces_the_compiler_s_child_processes() {
        assert_eq!(
            CallgrindFixture::arguments_starting_with("--trace-children"),
            ["--trace-children=yes"]
        );
    }

    #[test]
    fn writes_each_process_s_profile_to_its_own_file() {
        assert_eq!(
            CallgrindFixture::arguments_starting_with("--callgrind-out-file"),
            ["--callgrind-out-file=/profiles/inventory.%p.callgrind"]
        );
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
    fn leaves_collection_off_at_the_start_of_each_thread() {
        assert_eq!(
            CallgrindFixture::arguments_starting_with("--collect-atstart"),
            Vec::<String>::new()
        );
    }

    struct RunOutcomeFixture;

    impl RunOutcomeFixture {
        const EXITED_WITH_SUCCESS: i32 = 0;
        const EXITED_WITH_PROGRAM_ERRORS: i32 = 256;
        const KILLED_BY_SEGMENTATION_FAULT: i32 = 11;
        const EXITED_WITH_PANIC: i32 = 101 << 8;

        fn of(raw_wait_status: i32) -> RunOutcome {
            RunOutcome::of(ExitStatus::from_raw(raw_wait_status))
        }
    }

    #[test]
    fn a_successful_run_is_accepted() {
        assert!(matches!(
            RunOutcomeFixture::of(RunOutcomeFixture::EXITED_WITH_SUCCESS),
            RunOutcome::Accepted
        ));
    }

    #[test]
    fn a_run_that_reports_program_errors_is_rejected() {
        assert!(matches!(
            RunOutcomeFixture::of(RunOutcomeFixture::EXITED_WITH_PROGRAM_ERRORS),
            RunOutcome::Rejected
        ));
    }

    #[test]
    fn a_run_killed_by_a_signal_crashed() {
        assert!(matches!(
            RunOutcomeFixture::of(RunOutcomeFixture::KILLED_BY_SEGMENTATION_FAULT),
            RunOutcome::Crashed
        ));
    }

    #[test]
    fn a_run_that_panicked_crashed() {
        assert!(matches!(
            RunOutcomeFixture::of(RunOutcomeFixture::EXITED_WITH_PANIC),
            RunOutcome::Crashed
        ));
    }
}
