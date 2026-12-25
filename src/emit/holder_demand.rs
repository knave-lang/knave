use super::arrival::Arrival;
use super::arrivals::Arrivals;
use super::demand::Demand;

pub(super) struct HolderDemand {
    held: Demand,
}

impl HolderDemand {
    pub(super) fn of(held: Demand) -> Self {
        Self { held }
    }

    pub(super) fn with_component(self) -> Demand {
        (self.held).with_head(self.held.need().head().of_component())
    }

    pub(super) fn read(self) -> Demand {
        self.read_at(Arrival::Completed)
    }

    pub(super) fn read_at(self, moment: Arrival) -> Demand {
        let settled = self.held.arrivals().settled().max(moment);
        (self.held)
            .with_head(self.held.need().head().read())
            .arriving(Arrivals::settled_at(settled).with_head(moment))
    }

    pub(super) fn coerced(self) -> Demand {
        let head = self.held.need().head();
        let arrivals = self.held.arrivals();
        let head_arrival = if head.is_read() {
            arrivals.head()
        } else {
            arrivals.settled()
        };
        (self.held)
            .with_head(head.read())
            .arriving(arrivals.with_head(head_arrival))
    }

    pub(super) fn opened(self) -> Demand {
        let head = self.held.need().head();
        if head.is_read() {
            Demand::READ.arriving(self.held.arrivals().head().max(Arrival::Completed))
        } else {
            self.held.with_head(head.opened())
        }
    }
}
