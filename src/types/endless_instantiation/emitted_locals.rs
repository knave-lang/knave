use rustc_hash::FxHashMap;

use super::{EmittedTypes, TypeShape};
use crate::core::BindingId;
use crate::types::ty::Type;
use crate::types::typed::{TypedBinder, TypedPattern, TypedPatternKind};
use crate::types::unborrowed::Unborrowed;

pub(super) struct EmittedLocals<'p> {
    types: EmittedTypes<'p>,
    bound: FxHashMap<BindingId, Type>,
}

impl<'p> EmittedLocals<'p> {
    pub(super) fn new(types: EmittedTypes<'p>) -> Self {
        Self {
            types,
            bound: FxHashMap::default(),
        }
    }

    pub(super) fn get(&self, local: BindingId) -> Option<&Type> {
        self.bound.get(&local)
    }

    pub(super) fn bind(&mut self, local: BindingId, ty: Type) {
        self.bound.insert(local, ty);
    }

    pub(super) fn bind_pattern(&mut self, pattern: &TypedPattern, matched: &Type) {
        match &pattern.kind {
            TypedPatternKind::Bind(binder) => self.bind(binder.binding, matched.clone()),
            TypedPatternKind::Variant(_, parts) | TypedPatternKind::Struct(_, parts) => {
                self.bind_parts(pattern, parts, matched);
            }
            TypedPatternKind::Wildcard | TypedPatternKind::Literal(..) => {}
        }
    }

    fn bind_parts(&mut self, whole: &TypedPattern, parts: &[TypedPattern], matched: &Type) {
        let held = self.types.matched_parts(whole, Unborrowed::of(matched));
        if held.len() != parts.len() {
            for binder in whole.binders() {
                self.bind_unknown(binder);
            }
            return;
        }
        for (part, held) in parts.iter().zip(held) {
            self.bind_pattern(part, &Self::reached_through(matched, held));
        }
    }

    fn bind_unknown(&mut self, binder: &TypedBinder) {
        self.bind(
            binder.binding,
            TypeShape::of(&binder.ty).without_references(),
        );
    }

    fn reached_through(matched: &Type, held: Type) -> Type {
        match matched {
            Type::Mut(_, inner) if !matches!(**inner, Type::Ref(..)) => Type::mutable(held),
            Type::Ref(..) | Type::Mut(..) => Type::shared(held),
            _ => held,
        }
    }
}
