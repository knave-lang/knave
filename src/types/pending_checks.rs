use super::fields::GuardedRead;
use super::pending_mode_check::PendingModeCheck;

pub struct PendingChecks {
    pub modes: Vec<PendingModeCheck>,
    pub(in crate::types) guarded_reads: Vec<GuardedRead>,
}
