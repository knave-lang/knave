use super::point_id::PointId;

#[derive(Clone, Copy)]
pub struct CallWait {
    pub evaluated_at: PointId,
    pub called_at: PointId,
}
