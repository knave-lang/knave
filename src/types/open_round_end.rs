use super::bounds::HeldBound;
use super::open_reports::OpenReports;

pub(super) struct OpenRoundEnd {
    pub(super) missing: OpenReports,
    pub(super) held: Vec<HeldBound>,
    pub(super) fixed_later: bool,
}
