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

    pub fn lending(self, lent: Holdings) -> Self {
        Self { lent, ..self }
    }

    pub fn beneath(&self) -> Holdings {
        self.held.referent()
    }

    pub fn all(&self) -> Holdings {
        self.held.clone().merged(self.lent.clone())
    }

    pub fn into_all(self) -> Holdings {
        self.held.merged(self.lent)
    }

    pub fn parts(&self) -> [&Holdings; 2] {
        [&self.held, &self.lent]
    }
}
