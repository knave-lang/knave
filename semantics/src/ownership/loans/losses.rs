use rustc_hash::FxHashMap;

use super::awaiting::AwaitedLoans;
use super::holdings::Holdings;
use super::lost_slots::LostSlots;
use super::waiting::CallWait;
use crate::core::BindingId;
use crate::types::TypedExpr;

#[derive(Default)]
pub struct Losses<'w> {
    pub defined: FxHashMap<BindingId, LostSlots>,
    pub stored_into: Vec<Holdings>,
    pub received: Vec<Received<'w>>,
    pub unfollowed: Vec<Holdings>,
    pub given_to_closures: Vec<GivenToClosures>,
    pub awaited: AwaitedLoans,
}

pub struct Received<'w> {
    pub callee: &'w TypedExpr,
    pub wait: CallWait,
    pub held: Holdings,
}

pub struct GivenToClosures {
    pub closures: Holdings,
    pub given: Holdings,
}
