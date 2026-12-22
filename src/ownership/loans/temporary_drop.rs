use super::loan_id::LoanId;
use super::point_id::PointId;

pub struct TemporaryDrop {
    pub loan: LoanId,
    pub point: PointId,
}
