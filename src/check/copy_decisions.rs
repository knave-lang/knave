use rustc_hash::{FxHashMap, FxHashSet};

use super::changed_copies::ChangedCopies;
use super::checked_program::CheckedProgram;
use super::refused_check::RefusedCheck;
use crate::core::BindingId;
use crate::types::{InferredCopies, InheritedRules, NeededCopies, RunRules, Type};

#[derive(Default)]
pub(super) struct CopyDecisions {
    changed_structs: Option<FxHashSet<BindingId>>,
    needed: NeededCopies,
}

impl CopyDecisions {
    pub(super) fn learn_from(&mut self, first: &CheckedProgram) {
        self.learn_changed_structs(first);
        self.needed.repeated = first.ownership.needed_copies.repeated.clone();
    }

    pub(super) fn keep_every_write_of(&self, checked: &CheckedProgram) -> bool {
        (self.needed.beside_writes).include_all_of(&checked.ownership.needed_copies.beside_writes)
    }

    pub(super) fn learn_lost_writes(&mut self, checked: &CheckedProgram) {
        let new_structs = self.changed_structs.is_none();
        self.learn_changed_structs(checked);
        if !(new_structs && self.any_struct_changes()) {
            (self.needed.beside_writes)
                .extend(checked.ownership.needed_copies.beside_writes.clone());
        }
    }

    pub(super) fn need_no_other_run(&self) -> bool {
        !self.any_struct_changes() && self.needed.repeated.is_empty()
    }

    pub(super) fn unlearned_repeated_in<'r>(
        &self,
        refused: &'r RefusedCheck,
    ) -> Option<&'r InferredCopies> {
        (refused.repeated_copies())
            .filter(|copied| self.needed.repeated.is_empty() && !copied.is_empty())
    }

    pub(super) fn run_rules(
        &self,
        pins: &FxHashMap<BindingId, Type>,
        inherited: InheritedRules,
    ) -> RunRules {
        let mut inferred_copies = self.needed.repeated.clone();
        inferred_copies.extend(self.needed.beside_writes.clone());
        RunRules {
            changed_structs: self.changed_structs.clone().unwrap_or_default(),
            inferred_copies,
            pins: pins.clone(),
            inherited,
            ..RunRules::default()
        }
    }

    fn learn_changed_structs(&mut self, checked: &CheckedProgram) {
        (self.changed_structs).get_or_insert_with(|| ChangedCopies::of(&checked.program));
    }

    fn any_struct_changes(&self) -> bool {
        (self.changed_structs.as_ref()).is_some_and(|structs| !structs.is_empty())
    }
}
