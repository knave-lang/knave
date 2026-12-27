use super::body_builder::BodyBuilder;
use super::crossed_layers::CrossedLayers;
use super::holdings::Holdings;
use super::point_id::PointId;

pub struct Walked {
    pub end: PointId,
    pub held: Holdings,
}

impl Walked {
    pub fn at(end: PointId) -> Self {
        Self {
            end,
            held: Holdings::default(),
        }
    }

    pub fn unreached(builder: &mut BodyBuilder<'_>) -> Self {
        Self::at(builder.join(&[]))
    }

    pub fn holding(end: PointId, held: Holdings) -> Self {
        Self { end, held }
    }

    pub fn holds_nothing(&self) -> bool {
        self.held.loans().next().is_none() && self.held.values().next().is_none()
    }

    pub fn beneath(self, layers: usize) -> Self {
        Self {
            held: CrossedLayers::from(layers).dropped_from(self.held),
            ..self
        }
    }
}
