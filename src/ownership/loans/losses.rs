use rustc_hash::FxHashMap;

use super::holdings::Holdings;
use super::lost_slots::LostSlots;
use super::point_id::PointId;
use crate::core::BindingId;

#[derive(Default)]
pub struct Losses {
    pub defined: FxHashMap<BindingId, LostSlots>,
    pub stored_into: Vec<Holdings>,
    pub received: Vec<(PointId, Holdings)>,
    pub unfollowed: Vec<Holdings>,
    pub given_to_closures: Vec<GivenToClosures>,
}

pub struct GivenToClosures {
    pub closures: Holdings,
    pub given: Holdings,
}
