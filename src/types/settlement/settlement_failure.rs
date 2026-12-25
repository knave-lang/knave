use crate::diagnostic::Diagnostics;

pub(in crate::types) enum SettlementFailure {
    Refused(Diagnostics),
    Waiting(Diagnostics),
}
