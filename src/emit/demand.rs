use super::arrival::Arrival;
use super::need::{Head, Need, Settling};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Demand {
    need: Need,
    arrival: Arrival,
}

impl Demand {
    pub(super) const SETTLED: Self = Self::of(Settling::Settled);
    pub(super) const OPEN: Self = Self::of(Settling::Open);
    pub(super) const READ: Self = Self {
        need: Need::of(Settling::Read),
        arrival: Arrival::Completed,
    };

    pub(super) const fn of(settling: Settling) -> Self {
        Self {
            need: Need::of(settling),
            arrival: Arrival::Now,
        }
    }

    pub(super) fn need(self) -> Need {
        self.need
    }

    pub(super) fn arrival(self) -> Arrival {
        self.arrival
    }

    pub(super) fn with_head(self, head: Head) -> Self {
        Self {
            need: self.need.with_head(head),
            ..self
        }
    }

    pub(super) fn arriving(self, arrival: Arrival) -> Self {
        Self { arrival, ..self }
    }

    pub(super) fn of_read_head(self) -> Self {
        self.with_head(self.need.head().read())
            .arriving(self.arrival.max(Arrival::Completed))
    }

    pub(super) fn of_opened(self) -> Self {
        let head = self.need.head();
        if head.is_read() {
            Self::READ.arriving(self.arrival.max(Arrival::Completed))
        } else {
            self.with_head(head.opened())
        }
    }
}
