use super::holder_drops::HolderDrops;
use super::loan_id::LoanId;
use super::place_access::PlaceAccess;
use super::point_id::PointId;
use super::point_index::PointIndex;
use super::value_index::ValueIndex;

pub struct IndexedPoints {
    pub values: ValueIndex,
    pub drops: HolderDrops,
    pub received: PointIndex<LoanId>,
    pub accesses: PointIndex<PlaceAccess>,
    pub successors: PointIndex<PointId>,
}
