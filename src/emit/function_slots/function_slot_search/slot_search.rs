use super::callee_slots::CalleeSlots;
use crate::emit::function_slots::slot_calls::SlotCalls;
use crate::emit::function_slots::slot_entry::TypeReach;
use crate::emit::function_slots::slot_flows::SlotFlows;
use crate::emit::function_slots::slot_shapes::SlotShapes;
use crate::types::{Type, TypedExpr};

pub(super) trait SlotSearch<'a> {
    fn expr(&mut self, expr: &TypedExpr, reach: TypeReach) -> Type;
    fn callees(&self) -> CalleeSlots<'a>;
    fn shapes(&mut self) -> SlotShapes<'_>;
    fn flows(&mut self) -> SlotFlows<'_>;
    fn calls(&mut self) -> SlotCalls<'_>;
}
