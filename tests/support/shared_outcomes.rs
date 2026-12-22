use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use super::{Fixture, StageOutcome};

type OutcomeCell = Arc<OnceLock<Arc<StageOutcome>>>;

pub struct SharedOutcomes {
    cells: Mutex<BTreeMap<PathBuf, OutcomeCell>>,
}

impl SharedOutcomes {
    pub const fn new() -> Self {
        Self {
            cells: Mutex::new(BTreeMap::new()),
        }
    }

    pub fn of_process() -> &'static Self {
        static OF_PROCESS: SharedOutcomes = SharedOutcomes::new();
        &OF_PROCESS
    }

    pub fn stage_report(&self, path: &Path) -> String {
        self.stage_outcome(path).report().to_string()
    }

    pub fn run_report(&self, path: &Path) -> String {
        Fixture::load(path).run_report_of(&self.stage_outcome(path))
    }

    pub fn get_or_compute(
        &self,
        path: &Path,
        compute: impl FnOnce() -> StageOutcome,
    ) -> Arc<StageOutcome> {
        let cell = self.cell(path);
        Arc::clone(cell.get_or_init(|| Arc::new(compute())))
    }

    fn stage_outcome(&self, path: &Path) -> Arc<StageOutcome> {
        self.get_or_compute(path, || Fixture::load(path).stage_outcome())
    }

    fn cell(&self, path: &Path) -> OutcomeCell {
        let mut cells = self.cells.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(cells.entry(path.to_path_buf()).or_default())
    }
}
