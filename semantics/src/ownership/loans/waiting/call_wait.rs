use crate::ownership::loans::point_id::PointId;

#[derive(Clone, Copy)]
pub struct CallWait {
    pub evaluated_at: PointId,
    pub called_at: PointId,
}
