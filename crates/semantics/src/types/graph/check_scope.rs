use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::expand::Program;
use crate::types::deferred_definitions::DeferredDefinitions;
use crate::types::written_bodies::WrittenBodies;

pub(super) struct CheckScope {
    pub(super) deferred: FxHashSet<BindingId>,
    pub(super) macro_helpers: FxHashSet<BindingId>,
    pub(super) always_checked: FxHashSet<BindingId>,
    pub(super) written: WrittenBodies,
}

impl CheckScope {
    pub(super) fn of(program: &Program) -> Self {
        let written = WrittenBodies::of(&program.modules);
        let always_checked = written.iter().collect();
        Self {
            deferred: DeferredDefinitions::of(program, &always_checked),
            macro_helpers: program.prelude_macro_helpers(),
            always_checked,
            written,
        }
    }

    pub(super) fn whole(program: &Program) -> Self {
        let written = WrittenBodies::of(&program.modules);
        Self {
            deferred: FxHashSet::default(),
            macro_helpers: FxHashSet::default(),
            always_checked: written.iter().collect(),
            written,
        }
    }

    pub(super) fn of_macro_code(program: &Program, macro_code: Vec<BindingId>) -> Self {
        let written = WrittenBodies::of(&program.modules);
        let always_checked = written.iter().chain(macro_code).collect();
        Self {
            deferred: DeferredDefinitions::of(program, &always_checked),
            macro_helpers: FxHashSet::default(),
            always_checked,
            written,
        }
    }
}
