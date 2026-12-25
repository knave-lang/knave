use rustc_hash::{FxHashMap, FxHashSet};

use super::functions::{FunctionTable, ParamMode};
use super::known_copies::KnownCopies;
use super::value_kinds::ValueKind;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::{ModeDemands, ModeWalk, TailRecurrence, Type, TypedBlock};

pub struct UsageCollector<'a> {
    functions: &'a FunctionTable,
    modes: &'a FxHashMap<BindingId, ParamMode>,
    copies: &'a KnownCopies<'a>,
    tracked: FxHashMap<BindingId, ValueKind>,
    required: FxHashMap<BindingId, ParamMode>,
    callees: FxHashSet<BindingId>,
    owning_uses: FxHashMap<BindingId, Span>,
    changing_uses: FxHashMap<BindingId, Span>,
}

pub struct Usage {
    pub required: FxHashMap<BindingId, ParamMode>,
    pub kinds: FxHashMap<BindingId, ValueKind>,
    pub callees: FxHashSet<BindingId>,
    pub owning_uses: FxHashMap<BindingId, Span>,
    pub changing_uses: FxHashMap<BindingId, Span>,
}

impl<'a> UsageCollector<'a> {
    pub fn new(
        functions: &'a FunctionTable,
        modes: &'a FxHashMap<BindingId, ParamMode>,
        copies: &'a KnownCopies<'a>,
        tracked: FxHashMap<BindingId, ValueKind>,
    ) -> Self {
        Self {
            functions,
            modes,
            copies,
            tracked,
            required: FxHashMap::default(),
            callees: FxHashSet::default(),
            owning_uses: FxHashMap::default(),
            changing_uses: FxHashMap::default(),
        }
    }

    pub fn collect(mut self, body: &TypedBlock, recurrence: TailRecurrence) -> Usage {
        ModeWalk::new(&mut self, recurrence).body(body);
        Usage {
            required: self.required,
            kinds: self.tracked,
            callees: self.callees,
            owning_uses: self.owning_uses,
            changing_uses: self.changing_uses,
        }
    }
}

impl ModeDemands for UsageCollector<'_> {
    fn callee_modes(&mut self, callee: BindingId) -> Vec<ParamMode> {
        self.callees.insert(callee);
        let parameters = self.functions.get(callee).map(|function| &function.params);
        parameters
            .into_iter()
            .flatten()
            .map(|slot| {
                let mode = self.modes.get(&slot.binding).copied();
                mode.unwrap_or(ParamMode::Own)
            })
            .collect()
    }

    fn tracks(&self, binding: BindingId) -> bool {
        self.tracked.contains_key(&binding)
    }

    fn require(&mut self, binding: BindingId, mode: ParamMode, span: Span) {
        let kind = self.tracked[&binding];
        let needed = kind.need(mode);
        let required = self.required.entry(binding).or_insert(ParamMode::Copy);
        *required = kind.stronger(*required, needed);
        match needed {
            ParamMode::Own => {
                self.owning_uses.entry(binding).or_insert(span);
            }
            ParamMode::Mut => {
                self.changing_uses.entry(binding).or_insert(span);
            }
            ParamMode::Copy | ParamMode::Ref => {}
        }
    }

    fn moves_when_owned(&self, ty: &Type) -> bool {
        !self.copies.rules().is_copy(ty)
    }

    fn moves_out_of_its_owner(&self, part: &Type) -> bool {
        !self.copies.include(part)
    }
}
