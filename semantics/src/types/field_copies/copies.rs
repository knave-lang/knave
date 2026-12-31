use std::rc::Rc;

use super::checked_bindings::CheckedBindings;
use super::copied_bindings::CopiedBindings;
use super::placed_copies::PlacedCopies;
use crate::core::BindingId;
use crate::types::field_copies::CopyPlan;

#[derive(Default)]
pub struct FieldCopies {
    plan: Rc<CopyPlan>,
    started: CopiedBindings,
    checked: CheckedBindings,
    placed: PlacedCopies,
}

impl FieldCopies {
    pub(super) fn new(
        plan: Rc<CopyPlan>,
        started: CopiedBindings,
        checked: CheckedBindings,
    ) -> Self {
        Self {
            plan,
            started,
            checked,
            placed: PlacedCopies::default(),
        }
    }

    pub(super) fn place(&mut self, placed: PlacedCopies) {
        self.placed = placed;
    }

    pub(in crate::types) fn plan(&self) -> Rc<CopyPlan> {
        Rc::clone(&self.plan)
    }

    pub fn is_copied(&self, reader: BindingId) -> bool {
        self.plan.copying().contains(&reader)
    }

    pub(in crate::types) fn started(&self) -> &CopiedBindings {
        &self.started
    }

    pub fn checked(&self) -> &CheckedBindings {
        &self.checked
    }

    pub fn placed(&self) -> &PlacedCopies {
        &self.placed
    }
}
