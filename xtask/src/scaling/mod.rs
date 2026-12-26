mod failure;
mod growth;
mod known_slowdown;
mod module_file;
mod program_files;
mod program_growth;
mod program_meter;
mod scaled_program;
mod scaling_results;
mod scaling_tests;
mod subject_growth;
mod values_by_size;
mod verdict;

use std::path::Path;
use std::process::ExitCode;

use clap::Args;

use crate::bench::MeasuringCompilers;
use crate::failure::TaskFailure;
use crate::language::LanguageSource;
use crate::workspace::CargoWorkspace;
use known_slowdown::KnownSlowdown;
use scaling_results::ScalingResults;
use scaling_tests::ScalingTests;

#[derive(Args)]
pub struct ScalingTask {}

impl ScalingTask {
    const PROGRAMS: &'static str = "target/scaling/programs";
    const PROFILES: &'static str = "target/scaling/profiles";

    pub fn run(&self, root: &Path) -> ExitCode {
        self.measure(root)
            .and_then(|results| {
                println!("{}", results.table());
                results.check(&KnownSlowdown::ALL)
            })
            .map(|pass_line| {
                print!("{pass_line}");
                ExitCode::SUCCESS
            })
            .unwrap_or_else(|failure| failure.report())
    }

    fn measure(&self, root: &Path) -> Result<ScalingResults, TaskFailure> {
        ScalingTests::new(
            MeasuringCompilers::last_built(root, root.join(Self::PROFILES))?,
            root.join(Self::PROGRAMS),
            LanguageSource::find(&CargoWorkspace::read(root)?)?.extension()?,
        )
        .run()
    }
}
