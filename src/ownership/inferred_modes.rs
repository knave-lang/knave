use rustc_hash::FxHashMap;

use super::copied_parameters::CopiedParameters;
use super::functions::ParamMode;
use super::usage::Usage;
use crate::core::BindingId;
use crate::source::Span;

pub struct InferredModes {
    modes: FxHashMap<BindingId, ParamMode>,
    first_owning_uses: FxHashMap<BindingId, Span>,
}

impl InferredModes {
    pub fn new(initial: FxHashMap<BindingId, ParamMode>) -> Self {
        Self {
            modes: initial,
            first_owning_uses: FxHashMap::default(),
        }
    }

    pub fn modes(&self) -> &FxHashMap<BindingId, ParamMode> {
        &self.modes
    }

    pub fn first_owning_use(&self, parameter: BindingId) -> Option<Span> {
        self.first_owning_uses.get(&parameter).copied()
    }

    pub fn raise(&mut self, usage: Usage, copied: &CopiedParameters) -> bool {
        let mut changed = false;
        for (parameter, needed) in usage.required {
            let current = self.modes[&parameter];
            let stronger = usage.kinds[&parameter].stronger(current, needed);
            if stronger == current {
                continue;
            }
            self.modes.insert(parameter, stronger);
            for copy in copied.copies_of(parameter) {
                self.modes.insert(*copy, stronger);
            }
            changed = true;
            if stronger == ParamMode::Own {
                self.first_owning_uses
                    .insert(parameter, usage.owning_uses[&parameter]);
            }
        }
        changed
    }
}
