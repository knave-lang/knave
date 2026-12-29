use super::pending_mode_check::PendingModeCheck;
use crate::types::fields::PossiblyPrivateRead;

pub struct PendingChecks {
    pub modes: Vec<PendingModeCheck>,
    pub(in crate::types) possibly_private_reads: Vec<PossiblyPrivateRead>,
}
