use super::holder_drops::HolderDrops;
use super::place_access::PlaceAccess;
use super::point_id::PointId;
use super::point_index::PointIndex;
use super::received_loan::ReceivedLoan;
use super::value_index::ValueIndex;

pub struct IndexedPoints {
    pub values: ValueIndex,
    pub drops: HolderDrops,
    pub received: PointIndex<ReceivedLoan>,
    pub accesses: PointIndex<PlaceAccess>,
    pub successors: PointIndex<PointId>,
}
