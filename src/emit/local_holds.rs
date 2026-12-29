use rustc_hash::FxHashMap;

use super::closure_hold::ClosureHold;
use super::held_arguments::HeldArguments;
use super::held_closures::HeldClosures;
use crate::core::BindingId;
use crate::types::{
    DeclaredHolders, DeclaredParts, Type, TypedPattern, TypedPatternKind, TypedProgram,
};

pub(super) struct LocalHolds<'a> {
    program: &'a TypedProgram,
    holders: DeclaredHolders<'a>,
    recorded: FxHashMap<BindingId, HeldClosures>,
}

impl<'a> LocalHolds<'a> {
    pub(super) fn new(program: &'a TypedProgram, holders: DeclaredHolders<'a>) -> Self {
        Self {
            program,
            holders,
            recorded: FxHashMap::default(),
        }
    }

    pub(super) fn record(&mut self, local: BindingId, held: HeldClosures) {
        self.recorded.insert(local, held);
    }

    pub(super) fn record_pattern(&mut self, pattern: &TypedPattern, held: &HeldClosures) {
        match &pattern.kind {
            TypedPatternKind::Bind(binder) => {
                let bound = HeldClosures::all(&binder.ty, ClosureHold::Unknown).joined(held);
                self.record(binder.binding, bound.taken_out());
            }
            TypedPatternKind::Variant(variant, parts) => {
                self.record_parts(parts, self.holders.payloads(*variant), held);
            }
            TypedPatternKind::Struct(owner, parts) => {
                self.record_parts(parts, self.holders.fields(*owner), held);
            }
            TypedPatternKind::Wildcard | TypedPatternKind::Literal(..) => {}
        }
    }

    fn record_parts(
        &mut self,
        patterns: &[TypedPattern],
        declared: Option<DeclaredParts<'_>>,
        held: &HeldClosures,
    ) {
        let parts = declared.map(|declared| HeldArguments::parts_of(&declared, held));
        for (pattern, part) in patterns.iter().zip(parts.into_iter().flatten()) {
            self.record_pattern(pattern, &part);
        }
    }

    pub(super) fn of(&self, local: BindingId, ty: &Type) -> HeldClosures {
        match self.recorded.get(&local) {
            Some(held) => held.clone().moved_whole(),
            None if self.is_parameter(local) => HeldClosures::all(ty, ClosureHold::Settled),
            None => HeldClosures::all(ty, ClosureHold::Unknown),
        }
    }

    fn is_parameter(&self, local: BindingId) -> bool {
        (self.program.ownership.parameter_modes)
            .mode(local)
            .is_some()
    }
}
