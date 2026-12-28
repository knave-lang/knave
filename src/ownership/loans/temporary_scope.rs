use super::point_id::PointId;

#[derive(Clone, Default)]
pub struct TemporaryScope {
    ended: Option<PointId>,
}

impl TemporaryScope {
    pub fn end_at(&mut self, point: PointId) {
        self.ended.get_or_insert(point);
    }

    pub fn is_open_at(&self, point: PointId) -> bool {
        self.ended.is_none_or(|ended| point < ended)
    }
}
