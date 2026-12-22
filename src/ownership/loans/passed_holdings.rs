use super::holdings::Holdings;

pub struct PassedHoldings {
    held: Holdings,
    lent: Holdings,
    beneath: Option<Holdings>,
}

impl PassedHoldings {
    pub fn kept(held: Holdings) -> Self {
        Self {
            held,
            lent: Holdings::default(),
            beneath: None,
        }
    }

    pub fn lending(self, lent: Holdings) -> Self {
        Self { lent, ..self }
    }

    pub fn over(self, beneath: Holdings) -> Self {
        Self {
            beneath: Some(beneath),
            ..self
        }
    }

    pub fn beneath(&self) -> Holdings {
        self.beneath.clone().unwrap_or_else(|| self.held.referent())
    }

    pub fn all(&self) -> Holdings {
        self.held.clone().merged(self.lent.clone())
    }
}
