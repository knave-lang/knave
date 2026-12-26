use super::bounds::HeldBound;
use super::fields::GuardedRead;
use super::open_reports::OpenReports;

pub(super) struct OpenRoundEnd {
    pub(super) missing: OpenReports,
    pub(super) held: Vec<HeldBound>,
    pub(super) guarded_reads: Vec<GuardedRead>,
    pub(super) fixed_later: bool,
}
