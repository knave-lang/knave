use super::holdings::Holdings;

pub struct PassedHoldings {
    held: Holdings,
    lent: Holdings,
}

impl PassedHoldings {
    pub fn kept(held: Holdings) -> Self {
        Self {
            held,
            lent: Holdings::default(),
        }
    }

    pub fn lending(held: Holdings, lent: Holdings) -> Self {
        Self { held, lent }
    }

    pub fn beneath(&self) -> Holdings {
        self.held.referent()
    }

    pub fn held(&self) -> &Holdings {
        &self.held
    }

    pub fn is_empty(&self) -> bool {
        [&self.held, &self.lent]
            .into_iter()
            .all(|held| held.loans().next().is_none() && held.values().next().is_none())
    }

    pub fn all(&self) -> Holdings {
        self.held.clone().merged(self.lent.clone())
    }
}
