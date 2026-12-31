use super::failing_definitions::FailingDefinitions;
use crate::ownership::KeptValueReports;
use crate::types::RefusedRun;

pub(super) struct RefusedTyping {
    pub(super) run: RefusedRun,
    pub(super) kept_values: KeptValueReports,
    pub(super) failing_definitions: Option<Box<FailingDefinitions>>,
}

impl From<RefusedRun> for RefusedTyping {
    fn from(run: RefusedRun) -> Self {
        Self {
            run,
            kept_values: KeptValueReports::default(),
            failing_definitions: None,
        }
    }
}
