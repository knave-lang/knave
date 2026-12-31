use super::macro_runtime::MacroRuntime;
use super::saved_values::SavedCompileTimeValues;
use crate::core::BindingId;
use crate::interpret::{Closure, Value};

pub(super) struct MacroCode<'r> {
    runtime: &'r dyn MacroRuntime,
    saved: SavedCompileTimeValues,
}

impl<'r> MacroCode<'r> {
    pub(super) fn new(runtime: &'r dyn MacroRuntime) -> Self {
        Self {
            runtime,
            saved: SavedCompileTimeValues::default(),
        }
    }

    pub(super) fn adopt(&mut self, saved: SavedCompileTimeValues) {
        self.saved = saved;
    }

    pub(super) fn runtime(&self) -> &'r dyn MacroRuntime {
        self.runtime
    }

    pub(super) fn saved_closure(&self, binding: BindingId) -> Option<Closure> {
        self.saved.macro_closure(binding)
    }

    pub(super) fn saved_global(&self, binding: BindingId) -> Option<Value> {
        self.saved.global(binding)
    }
}
