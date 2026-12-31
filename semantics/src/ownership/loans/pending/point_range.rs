use crate::ownership::loans::point_id::PointId;

#[derive(Clone, Copy)]
pub struct PointRange {
    first: PointId,
    last: PointId,
}

impl PointRange {
    pub fn new(first: PointId, last: PointId) -> Self {
        Self { first, last }
    }

    pub fn at(point: PointId) -> Self {
        Self {
            first: point,
            last: point,
        }
    }

    pub fn after_its_first_point(self) -> Self {
        Self {
            first: self.first.next(),
            ..self
        }
    }

    pub fn is_one_point(&self) -> bool {
        self.first == self.last
    }

    pub fn last(&self) -> PointId {
        self.last
    }

    pub fn contains(&self, point: PointId) -> bool {
        (self.first..=self.last).contains(&point)
    }

    pub fn points(self) -> impl Iterator<Item = PointId> {
        (self.first.index()..=self.last.index()).map(PointId::new)
    }
}
