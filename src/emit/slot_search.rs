use super::callee_slots::CalleeSlots;
use super::slot_entry::TypeReach;
use super::slot_flows::SlotFlows;
use super::slot_shapes::SlotShapes;
use crate::types::{Type, TypedExpr};

pub(super) trait SlotSearch<'a> {
    fn expr(&mut self, expr: &TypedExpr, reach: TypeReach) -> Type;
    fn callees(&self) -> CalleeSlots<'a>;
    fn shapes(&mut self) -> SlotShapes<'_>;
    fn flows(&mut self) -> SlotFlows<'_>;
}
