use super::point_id::PointId;

#[derive(Clone, Copy)]
pub struct CallPoints {
    pub begun: PointId,
    pub made: PointId,
}
