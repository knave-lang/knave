use crate::ownership::KeptValueReports;
use crate::types::RefusedRun;

pub(super) struct RefusedCheck {
    pub(super) run: RefusedRun,
    pub(super) kept_values: KeptValueReports,
}

impl From<RefusedRun> for RefusedCheck {
    fn from(run: RefusedRun) -> Self {
        Self {
            run,
            kept_values: KeptValueReports::default(),
        }
    }
}
