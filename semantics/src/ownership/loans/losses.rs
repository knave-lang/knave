use rustc_hash::FxHashMap;

use super::holdings::Holdings;
use super::lost_slots::LostSlots;
use super::passed_holdings::PassedHoldings;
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

impl<'w> Losses<'w> {
    pub fn receive(
        &mut self,
        (callee, point): (&'w TypedExpr, PointId),
        passed: &[PassedHoldings],
    ) {
        if passed.iter().any(PassedHoldings::hold_a_lost_borrow) {
            self.received.push(Received {
                callee,
                point,
                held: Holdings::from(passed),
            });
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
