use rustc_hash::{FxHashMap, FxHashSet};

use super::copied_parameters::CopiedParameters;
use super::functions::ParamMode;
use super::usage::Usage;
use crate::core::BindingId;
use crate::source::Span;

pub struct InferredModes {
    modes: FxHashMap<BindingId, ParamMode>,
    first_owning_uses: FxHashMap<BindingId, Span>,
    possibly_changed: FxHashSet<BindingId>,
}

impl InferredModes {
    pub fn new(initial: FxHashMap<BindingId, ParamMode>) -> Self {
        Self {
            modes: initial,
            first_owning_uses: FxHashMap::default(),
            possibly_changed: FxHashSet::default(),
        }
    }

    pub fn modes(&self) -> &FxHashMap<BindingId, ParamMode> {
        &self.modes
    }

    pub fn first_owning_use(&self, parameter: BindingId) -> Option<Span> {
        self.first_owning_uses.get(&parameter).copied()
    }

    pub fn may_change(&self, parameter: BindingId) -> bool {
        self.possibly_changed.contains(&parameter)
    }

    pub fn raise(&mut self, usage: Usage, copied: &CopiedParameters) -> bool {
        self.possibly_changed.extend(usage.changing_uses.keys());
        let mut changed = false;
        for (parameter, needed) in usage.required {
            let current = self.modes[&parameter];
            let stronger = usage.kinds[&parameter].stronger(current, needed);
            if stronger == current {
                continue;
            }
            changed = true;
            for shared in copied.sharing(parameter) {
                self.modes.insert(shared, stronger);
                if stronger == ParamMode::Own {
                    let owning_use = usage.owning_uses[&parameter];
                    self.first_owning_uses.insert(shared, owning_use);
                }
            }
        }
        changed
    }

    pub fn own(&mut self, parameters: Vec<(BindingId, Span)>) -> bool {
        let changed = !parameters.is_empty();
        for (parameter, owning_use) in parameters {
            self.modes.insert(parameter, ParamMode::Own);
            self.first_owning_uses.insert(parameter, owning_use);
        }
        changed
    }
}
