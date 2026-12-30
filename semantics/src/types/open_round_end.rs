use super::bounds::HeldBound;
use super::fields::PossiblyPrivateRead;
use super::open_reports::OpenReports;

pub(super) struct OpenRoundEnd {
    pub(super) missing: OpenReports,
    pub(super) held: Vec<HeldBound>,
    pub(super) possibly_private_reads: Vec<PossiblyPrivateRead>,
    pub(super) fixed_later: bool,
}
