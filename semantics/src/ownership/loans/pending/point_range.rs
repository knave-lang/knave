use crate::ownership::loans::point_id::PointId;

#[derive(Clone, Copy)]
pub struct PointRange {
    first: PointId,
    last: PointId,
    on_every_path: bool,
}

impl PointRange {
    pub fn new(first: PointId, last: PointId) -> Self {
        Self {
            first,
            last,
            on_every_path: false,
        }
    }

    pub fn on_every_path(self) -> Self {
        Self {
            on_every_path: true,
            ..self
        }
    }

    pub fn is_on_every_path(&self) -> bool {
        self.on_every_path
    }

    pub fn after_its_first_point(self) -> Self {
        Self {
            first: self.first.next(),
            ..self
        }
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
