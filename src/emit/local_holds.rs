use rustc_hash::FxHashMap;

use super::closure_hold::ClosureHold;
use super::declared_holders::DeclaredHolders;
use super::held_closures::HeldClosures;
use crate::core::BindingId;
use crate::types::{Type, TypedPattern, TypedPatternKind, TypedProgram};

pub(super) struct LocalHolds<'a> {
    program: &'a TypedProgram,
    holders: DeclaredHolders<'a>,
    recorded: FxHashMap<BindingId, HeldClosures>,
}

impl<'a> LocalHolds<'a> {
    pub(super) fn new(program: &'a TypedProgram) -> Self {
        Self {
            program,
            holders: DeclaredHolders::new(program),
            recorded: FxHashMap::default(),
        }
    }

    pub(super) fn record(&mut self, local: BindingId, held: HeldClosures) {
        self.recorded.insert(local, held);
    }

    pub(super) fn record_pattern(&mut self, pattern: &TypedPattern, held: &HeldClosures) {
        match &pattern.kind {
            TypedPatternKind::Bind(binder) => {
                let bound = HeldClosures::in_parts_of(&binder.ty, held.marked());
                self.record(binder.binding, bound.taken_out());
            }
            TypedPatternKind::Variant(variant, parts) => {
                self.record_parts(parts, self.holders.payload_of(*variant, held.marked()));
            }
            TypedPatternKind::Struct(owner, parts) => {
                self.record_parts(parts, self.holders.fields_of(*owner, held.marked()));
            }
            TypedPatternKind::Wildcard | TypedPatternKind::Literal(..) => {}
        }
    }

    fn record_parts(&mut self, patterns: &[TypedPattern], parts: Vec<Type>) {
        for (pattern, part) in patterns.iter().zip(parts) {
            let held = HeldClosures::in_parts_of(&part, &part);
            self.record_pattern(pattern, &held);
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
