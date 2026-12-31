use std::path::{Path, PathBuf};

use super::callgrind::Callgrind;
use super::compiler::BuiltCompiler;
use super::counted_run::CountedRun;
use super::counter_run::CounterRun;
use super::entry_point_check::EntryPointCheck;
use super::measured_run::MeasuredRun;
use super::placed_compilers::PlacedCompilers;
use crate::failure::TaskFailure;
use crate::language::LanguageSource;
use crate::workspace::CargoWorkspace;

pub struct MeasuringCompilers {
    callgrind: Callgrind,
    counter_run: CounterRun,
}

impl MeasuringCompilers {
    pub fn new(callgrind: Callgrind, counter_run: CounterRun) -> Self {
        Self {
            callgrind,
            counter_run,
        }
    }

    pub fn last_built(root: &Path, profiles: PathBuf) -> Result<Self, TaskFailure> {
        let placed = PlacedCompilers::within(root);
        let workspace = CargoWorkspace::read(root)?;
        let compiler = BuiltCompiler {
            executable: placed.plain()?,
            crate_names: workspace.crate_names(),
        };
        let language_name = LanguageSource::find(&workspace)?.name()?;
        Ok(Self::new(
            Callgrind::new(compiler, EntryPointCheck::Enforced, profiles),
            CounterRun::new(placed.counting()?, language_name),
        ))
    }

    pub fn measure_all(&self, runs: &[MeasuredRun]) -> Result<Vec<CountedRun>, TaskFailure> {
        let profiled = self.callgrind.profile_all(runs)?;
        let counted = self.counter_run.count_all(runs)?;
        Ok(profiled
            .into_iter()
            .zip(counted)
            .map(|(profiled, counters)| CountedRun::new(profiled, counters))
            .collect())
    }
}
