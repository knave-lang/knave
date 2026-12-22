use super::crossed_layers::CrossedLayers;
use super::holdings::Holdings;

pub struct PassedHoldings {
    held: Holdings,
    lent: Holdings,
    crossed: CrossedLayers,
}

impl PassedHoldings {
    pub fn kept(held: Holdings) -> Self {
        Self {
            held,
            lent: Holdings::default(),
            crossed: CrossedLayers::default(),
        }
    }

    pub fn lending(held: Holdings, lent: Holdings) -> Self {
        Self {
            held,
            lent,
            crossed: CrossedLayers::default(),
        }
    }

    pub fn crossing(self, crossed: CrossedLayers) -> Self {
        Self { crossed, ..self }
    }

    pub fn beneath(&self) -> Holdings {
        self.crossed.dropped_from(self.held.referent())
    }

    pub fn all(&self) -> Holdings {
        self.held.clone().merged(self.lent.clone())
    }
}
