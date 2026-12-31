use super::fact_row::FactRow;
use crate::ownership::loans::point_id::PointId;

pub trait FactTransfer {
    fn transfer(&self, point: PointId, facts: &mut FactRow);
}
