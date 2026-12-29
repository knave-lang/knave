use rustc_hash::{FxHashMap, FxHashSet};

use super::refused_check::RefusedCheck;
use crate::core::BindingId;
use crate::ownership::{InPlaceChanges, OwnershipVerdict};
use crate::types::{InferredCopies, InheritedRules, RunRules, Type, TypedProgram};

#[derive(Default)]
pub(super) struct CopyDecisions {
    changed_structs: FxHashSet<BindingId>,
    copied_again: InferredCopies,
    copied_beside_changes: InferredCopies,
}

impl CopyDecisions {
    pub(super) fn learn_from(&mut self, typed: &TypedProgram, ownership: &OwnershipVerdict) {
        self.changed_structs = InPlaceChanges::losing_inferred_copy(typed);
        self.copied_again = ownership.inferred_copies.clone();
        if !self.changed_structs.is_empty() {
            self.copied_beside_changes = InferredCopies::default();
        }
    }

    pub(super) fn copy_beside_changes(&mut self, changed: InferredCopies) {
        self.copied_beside_changes.extend(changed);
    }

    pub(super) fn beside_changes(&self) -> InferredCopies {
        self.copied_beside_changes.clone()
    }

    pub(super) fn need_no_other_run(&self) -> bool {
        self.changed_structs.is_empty() && self.copy_nothing_again()
    }

    fn copy_nothing_again(&self) -> bool {
        self.copied_again.is_empty()
    }

    pub(super) fn unlearned_in<'r>(&self, refused: &'r RefusedCheck) -> Option<&'r InferredCopies> {
        (refused.inferred_copies()).filter(|copied| self.copy_nothing_again() && !copied.is_empty())
    }

    pub(super) fn rules_of_run(
        &self,
        pins: &FxHashMap<BindingId, Type>,
        inherited: InheritedRules,
    ) -> RunRules {
        RunRules {
            pins: pins.clone(),
            inherited,
            ..self.rules()
        }
    }

    pub(super) fn rules(&self) -> RunRules {
        let mut inferred_copies = self.copied_again.clone();
        inferred_copies.extend(self.copied_beside_changes.clone());
        RunRules {
            changed_structs: self.changed_structs.clone(),
            inferred_copies,
            ..RunRules::default()
        }
    }
}
