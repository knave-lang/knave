use super::arrival::Arrival;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Arrivals {
    settled: Arrival,
    head: Arrival,
}

impl Arrivals {
    pub(super) const fn settled_at(settled: Arrival) -> Self {
        Self {
            settled,
            head: Arrival::Now,
        }
    }

    pub(super) fn with_head(self, head: Arrival) -> Self {
        Self { head, ..self }
    }

    pub(super) fn settled(self) -> Arrival {
        self.settled
    }

    pub(super) fn head(self) -> Arrival {
        self.head
    }

    pub(super) fn resolved(self, resolve: impl Fn(Arrival) -> Arrival) -> Self {
        Self {
            settled: resolve(self.settled),
            head: resolve(self.head),
        }
    }

    pub(super) fn no_earlier_than(self, moment: Arrival) -> Self {
        self.resolved(|arrival| arrival.max(moment))
    }
}

impl From<Arrival> for Arrivals {
    fn from(settled: Arrival) -> Self {
        Self::settled_at(settled)
    }
}
