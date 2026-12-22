use rustc_hash::FxHashSet;

use super::function_slot_search::FunctionSlotSearch;
use super::held_types::HeldTypes;
use super::planned_program::PlannedProgram;
use super::slot_type::SlotType;
use super::written_sites::WrittenSites;
use crate::core::BindingId;
use crate::ownership::Subtree;
use crate::types::{TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct RefusedPointers<'a> {
    planned: PlannedProgram<'a>,
}

impl<'a> RefusedPointers<'a> {
    pub(super) fn of(planned: PlannedProgram<'a>) -> FxHashSet<BindingId> {
        if planned.pointers.is_empty() {
            return FxHashSet::default();
        }
        let refused = Self { planned };
        (planned.plan.reached().iter())
            .filter_map(|binding| planned.plan.definition(*binding))
            .filter(|definition| refused.concerns(definition))
            .flat_map(|definition| refused.within(definition))
            .collect()
    }

    fn concerns(&self, definition: &TypedDefinition) -> bool {
        self.planned.pointers.contains(definition.binding)
            || (Subtree::of(&definition.value).into_iter()).any(|expr| self.names_a_candidate(expr))
    }

    fn names_a_candidate(&self, expr: &TypedExpr) -> bool {
        matches!(
            &expr.kind,
            TypedExprKind::Leaf(TypedLeaf::Global(name)) if self.planned.pointers.contains(*name)
        )
    }

    fn within(&self, definition: &TypedDefinition) -> Vec<BindingId> {
        let slots = FunctionSlotSearch::of(self.planned, definition);
        let sites = WrittenSites::default();
        let held = HeldTypes::of(&slots, &sites);
        (slots.all())
            .filter(|(id, _)| held.of_slot(*id) == Some(SlotType::Captured))
            .flat_map(|(_, slot)| slot.pointer_of.iter().copied())
            .collect()
    }
}
