mod command_line;
mod directory;
#[cfg(test)]
mod fake_front_end;
mod file_copy;
mod finished_process;
mod footprint_files;
mod footprint_measure;
mod footprint_meter;
mod footprint_row;
mod footprint_table;
mod front_end;
mod front_ends;
mod lone_programs;
mod median;
mod memory_samples;
#[cfg(test)]
mod process_files;
mod process_tree;
mod process_usage;
mod program_work;
mod sample_worktrees;
mod session_batch;
mod unit;
mod work_ratio;

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Args;

use crate::bench::PlacedCompilers;
use crate::failure::TaskFailure;
use footprint_files::FootprintFiles;
use footprint_meter::FootprintMeter;
use footprint_table::FootprintTable;
use front_end::FrontEnd;
use front_ends::FrontEnds;
use process_tree::ProcessTree;

#[derive(Args)]
pub struct FootprintTask {}

impl FootprintTask {
    const SCRATCH: &'static str = "target/footprint";

    pub fn run(&self, root: &Path) -> ExitCode {
        Self::report(self.measure(root))
    }

    fn report(measured: Result<FootprintTable, TaskFailure>) -> ExitCode {
        match measured {
            Ok(table) => {
                print!("{}", table.written());
                ExitCode::SUCCESS
            }
            Err(failure) => failure.report(),
        }
    }

    fn measure(&self, root: &Path) -> Result<FootprintTable, TaskFailure> {
        let compilers = PlacedCompilers::within(root);
        let front_ends = FrontEnds {
            plain: FrontEnd::new(compilers.plain()?),
            counting: FrontEnd::new(compilers.counting()?),
        };
        let files = FootprintFiles::new(root, Self::empty_scratch(root)?);
        FootprintMeter::new(files, front_ends, ProcessTree::of_this_process()).measure()
    }

    fn empty_scratch(root: &Path) -> Result<PathBuf, TaskFailure> {
        let scratch = root.join(Self::SCRATCH);
        match fs::remove_dir_all(&scratch) {
            Err(error) if error.kind() != ErrorKind::NotFound => {
                Err(TaskFailure::unwritable(&scratch, error))
            }
            _ => Ok(scratch),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::footprint_measure::FootprintMeasure;
    use super::footprint_row::FootprintRow;
    use super::*;
    use crate::temporary_repository::TemporaryRepository;

    #[test]
    fn a_missed_target_does_not_fail_the_command() {
        let missed = FootprintRow::new(FootprintMeasure::START_UP, 270.0);
        assert!(!missed.meets_target());
        let table = FootprintTable::new(vec![missed], Vec::new());
        assert_eq!(FootprintTask::report(Ok(table)), ExitCode::SUCCESS);
    }

    #[test]
    fn a_failed_measurement_fails_the_command() {
        let failure = TaskFailure::new("no compiler".to_string());
        assert_eq!(FootprintTask::report(Err(failure)), ExitCode::FAILURE);
    }

    #[test]
    fn names_the_command_that_builds_the_compilers_it_measures() {
        let checkout = TemporaryRepository::outside_git("footprint-without-compilers");
        let failure = FootprintTask {}.measure(checkout.root()).err().unwrap();
        assert!(failure.to_string().contains("`cargo xtask bench measure`"));
    }

    #[test]
    fn starts_without_the_files_of_the_last_run() {
        let checkout = TemporaryRepository::outside_git("footprint-scratch");
        checkout.write("target/footprint/disk/worktree/target/main.rs", "");
        let scratch = FootprintTask::empty_scratch(checkout.root()).unwrap();
        assert_eq!(scratch, checkout.root().join("target/footprint"));
        assert!(!scratch.exists());
    }

    #[test]
    fn needs_no_last_run() {
        let checkout = TemporaryRepository::outside_git("footprint-first-run");
        assert!(FootprintTask::empty_scratch(checkout.root()).is_ok());
    }

    #[test]
    fn fails_when_it_cannot_remove_the_last_run() {
        let checkout = TemporaryRepository::outside_git("footprint-blocked-scratch");
        checkout.write("target/footprint", "a file, not a directory");
        assert!(FootprintTask::empty_scratch(checkout.root()).is_err());
    }
}
