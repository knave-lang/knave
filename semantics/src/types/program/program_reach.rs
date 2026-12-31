use std::collections::BTreeSet;
use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::entry_problems::EntryProblems;
use crate::core::{BindingId, ModuleId};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::instantiation::UnreachedFunctions;

#[derive(Default)]
pub struct ProgramReach {
    pub main: Option<BindingId>,
    pub reached: Vec<BindingId>,
    pub type_modules: FxHashMap<BindingId, ModuleId>,
    pub used_from_other_modules: FxHashSet<BindingId>,
    pub used_rust_types: BTreeSet<BindingId>,
    pub unreached: Rc<UnreachedFunctions>,
}

impl ProgramReach {
    pub fn required_main(&self, entry_file: Span) -> Result<BindingId, Diagnostic> {
        self.main
            .ok_or_else(|| EntryProblems::missing_main(entry_file))
    }
}
