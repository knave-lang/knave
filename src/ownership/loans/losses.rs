use rustc_hash::FxHashMap;

use super::holdings::Holdings;
use super::lost_slots::LostSlots;
use super::point_id::PointId;
use crate::core::BindingId;
use crate::types::TypedExpr;

#[derive(Default)]
pub struct Losses<'w> {
    pub defined: FxHashMap<BindingId, LostSlots>,
    pub stored_into: Vec<Holdings>,
    pub received: Vec<Received<'w>>,
    pub unfollowed: Vec<Holdings>,
    pub given_to_closures: Vec<GivenToClosures>,
}

pub struct Received<'w> {
    pub callee: &'w TypedExpr,
    pub called_at: PointId,
    pub point: PointId,
    pub held: Holdings,
}

pub struct GivenToClosures {
    pub closures: Holdings,
    pub given: Holdings,
}
