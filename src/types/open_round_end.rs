use super::bounds::HeldBound;
use crate::diagnostic::Diagnostics;

pub(super) struct OpenRoundEnd {
    pub(super) missing: Diagnostics,
    pub(super) held: Vec<HeldBound>,
    pub(super) fixed_later: bool,
}
