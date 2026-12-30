use crate::ownership::loans::point_id::PointId;

pub struct PointRange {
    first: PointId,
    last: PointId,
}

impl PointRange {
    pub fn new(first: PointId, last: PointId) -> Self {
        Self { first, last }
    }

    pub fn contains(&self, point: PointId) -> bool {
        (self.first..=self.last).contains(&point)
    }
}
