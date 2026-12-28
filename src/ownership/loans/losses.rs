use rustc_hash::FxHashMap;

use super::held_value::HeldValue;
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

impl Losses<'_> {
    pub fn held_by(&self, local: BindingId) -> Holdings {
        let held = Holdings::from(HeldValue::of(local));
        match self.defined.get(&local) {
            Some(lost) => held.merged(Holdings::from(lost.clone())),
            None => held,
        }
    }
}

pub struct Received<'w> {
    pub callee: &'w TypedExpr,
    pub point: PointId,
    pub held: Holdings,
}

pub struct GivenToClosures {
    pub closures: Holdings,
    pub given: Holdings,
}
