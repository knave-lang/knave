use crate::ownership::loans::known_holdings::KnownHoldings;

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct AwaitedHoldings {
    held: Option<Box<KnownHoldings>>,
}

impl AwaitedHoldings {
    pub fn is_empty(&self) -> bool {
        self.held.is_none()
    }

    pub fn joined_with(&self, known: &KnownHoldings) -> KnownHoldings {
        let mut joined = known.clone();
        if let Some(held) = &self.held {
            joined.extend(held);
        }
        joined
    }

    pub fn merged(self, other: Self) -> Self {
        match &other.held {
            Some(held) => Self::from(self.joined_with(held)),
            None => self,
        }
    }

    pub fn changed(self, change: impl FnOnce(KnownHoldings) -> KnownHoldings) -> Self {
        (self.held).map_or_else(Self::default, |held| Self::from(change(*held)))
    }
}

impl From<KnownHoldings> for AwaitedHoldings {
    fn from(known: KnownHoldings) -> Self {
        Self {
            held: (known != KnownHoldings::default()).then(|| Box::new(known)),
        }
    }
}
