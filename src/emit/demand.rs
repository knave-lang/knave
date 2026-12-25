use super::arrival::Arrival;
use super::arrivals::Arrivals;
use super::need::{Head, Need, Settling};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Demand {
    need: Need,
    arrivals: Arrivals,
}

impl Demand {
    pub(super) const SETTLED: Self = Self::of(Settling::Settled);
    pub(super) const OPEN: Self = Self::of(Settling::Open);
    pub(super) const READ: Self = Self {
        need: Need::of(Settling::Read),
        arrivals: Arrivals::settled_at(Arrival::Completed),
    };

    pub(super) const fn of(settling: Settling) -> Self {
        Self {
            need: Need::of(settling),
            arrivals: Arrivals::settled_at(Arrival::Now),
        }
    }

    pub(super) fn need(self) -> Need {
        self.need
    }

    pub(super) fn arrivals(self) -> Arrivals {
        self.arrivals
    }

    pub(super) fn settles_at_once(self) -> bool {
        self.need.settling() == Settling::Settled
            && !self.need.head().is_read()
            && self.arrivals.settled() == Arrival::Now
    }

    pub(super) fn with_head(self, head: Head) -> Self {
        Self {
            need: self.need.with_head(head),
            ..self
        }
    }

    pub(super) fn arriving(self, arrivals: impl Into<Arrivals>) -> Self {
        Self {
            arrivals: arrivals.into(),
            ..self
        }
    }

    pub(super) fn combined(self, other: Self) -> Self {
        let head_arrival = ([self, other].into_iter())
            .filter(|demand| demand.need.head().is_read())
            .map(|demand| demand.arrivals.head())
            .min();
        let settled = self.arrivals.settled().max(other.arrivals.settled());
        Self {
            need: Need::of(self.need.settling().max(other.need.settling()))
                .with_head(self.need.head().max(other.need.head())),
            arrivals: Arrivals::settled_at(settled).with_head(head_arrival.unwrap_or(Arrival::Now)),
        }
    }
}
