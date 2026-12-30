use crate::ownership::loans::point_id::PointId;
use crate::ownership::loans::walked::Walked;
use crate::types::TypedBinder;

pub struct BlockScope<'w> {
    pub walked: Walked,
    pub dropped: Vec<&'w TypedBinder>,
}

impl<'w> BlockScope<'w> {
    pub fn starting(at: PointId) -> Self {
        Self {
            walked: Walked::at(at),
            dropped: Vec::new(),
        }
    }

    pub fn at(self, walked: Walked) -> Self {
        Self { walked, ..self }
    }

    pub fn dropping(mut self, binders: impl IntoIterator<Item = &'w TypedBinder>) -> Self {
        self.dropped.extend(binders);
        self
    }
}
