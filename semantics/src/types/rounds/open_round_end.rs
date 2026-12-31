use super::open_reports::OpenReports;
use crate::types::bounds::HeldBound;
use crate::types::fields::PossiblyPrivateRead;

pub(in crate::types) struct OpenRoundEnd {
    pub(in crate::types) missing: OpenReports,
    pub(in crate::types) held: Vec<HeldBound>,
    pub(in crate::types) possibly_private_reads: Vec<PossiblyPrivateRead>,
    pub(in crate::types) fixed_later: bool,
}
