use rustc_hash::FxHashMap;

use super::functions::{FunctionInfo, ParamMode, ParamSlot};
use crate::core::BindingId;
use crate::source::Span;
use crate::types::{CopyRules, TailCalls, TypedArgument};

pub struct OwnedNextValues<'a> {
    copy: &'a CopyRules<'a>,
    modes: &'a FxHashMap<BindingId, ParamMode>,
}

impl<'a> OwnedNextValues<'a> {
    pub fn new(copy: &'a CopyRules<'a>, modes: &'a FxHashMap<BindingId, ParamMode>) -> Self {
        Self { copy, modes }
    }

    pub fn of(&self, binding: BindingId, function: &FunctionInfo) -> Vec<(BindingId, Span)> {
        (TailCalls::of(Some(binding), &function.lambda).arguments())
            .iter()
            .flat_map(|arguments| function.params.iter().zip(*arguments))
            .filter(|(slot, next)| {
                self.borrows_a_copy_type(slot) && self.is_owned_by_the_loop(next)
            })
            .map(|(slot, next)| (slot.binding, next.value.span))
            .collect()
    }

    fn borrows_a_copy_type(&self, slot: &ParamSlot) -> bool {
        slot.inferable
            && !slot.ty.is_held_as_view()
            && self.copy.is_copy(&slot.ty)
            && self.modes[&slot.binding] == ParamMode::Ref
    }

    fn is_owned_by_the_loop(&self, next: &TypedArgument) -> bool {
        let root = next.value.place_root();
        root.is_some_and(|root| self.modes.get(&root) == Some(&ParamMode::Own))
    }
}
