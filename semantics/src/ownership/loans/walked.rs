use super::body_builder::BodyBuilder;
use super::holdings::Holdings;
use super::pending::PointRange;
use super::point_id::PointId;
use crate::ownership::loan_slots::SlotMove;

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

    pub fn holding(end: PointId, held: Holdings) -> Self {
        Self { end, held }
    }

    pub fn stepped(self, builder: &mut BodyBuilder<'_>) -> Self {
        Self::carried_to(builder.join(&[self.end]), self.held, builder)
    }

    pub fn joined(branches: impl IntoIterator<Item = Self>, builder: &mut BodyBuilder<'_>) -> Self {
        let (ends, held): (Vec<PointId>, Vec<Holdings>) = branches
            .into_iter()
            .map(|branch| (branch.end, branch.held))
            .unzip();
        let held = held.into_iter().fold(Holdings::default(), Holdings::merged);
        Self::carried_to(builder.join(&ends), held, builder)
    }

    fn carried_to(end: PointId, held: Holdings, builder: &mut BodyBuilder<'_>) -> Self {
        (builder.locals().pending()).carry(&held, PointRange::at(end));
        Self { end, held }
    }

    pub fn exit(&self) -> (PointId, &Holdings) {
        (self.end, &self.held)
    }

    pub fn beneath(self, layers: usize) -> Self {
        Self {
            held: (0..layers).fold(self.held, |held, _| {
                held.moved(&SlotMove::TO_THE_REFERENT.into())
            }),
            ..self
        }
    }
}
