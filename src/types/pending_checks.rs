use super::fields::PossiblyPrivateRead;
use super::pending_mode_check::PendingModeCheck;

pub struct PendingChecks {
    pub modes: Vec<PendingModeCheck>,
    pub(in crate::types) possibly_private_reads: Vec<PossiblyPrivateRead>,
}
