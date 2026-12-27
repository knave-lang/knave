use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::emit::function_slots::slot_entry::TypeReach;
use crate::types::{
    DeclaredHolders, DeclaredParts, OpaqueTypes, Type, TypedBinder, TypedPattern, TypedPatternKind,
    TypedProgram,
};

pub(super) struct LocalSlots<'a> {
    program: &'a TypedProgram,
    holders: DeclaredHolders<'a>,
    shapes: FxHashMap<BindingId, Type>,
}

impl<'a> LocalSlots<'a> {
    pub(super) fn new(program: &'a TypedProgram) -> Self {
        Self {
            program,
            holders: DeclaredHolders::new(program.declarations.types(), &program.bindings),
            shapes: FxHashMap::default(),
        }
    }

    pub(super) fn get(&self, local: BindingId) -> Option<&Type> {
        self.shapes.get(&local)
    }

    pub(super) fn bind(&mut self, binder: &TypedBinder, shape: &Type) {
        self.shapes.insert(binder.binding, shape.clone());
    }

    pub(super) fn bind_pattern(&mut self, pattern: &TypedPattern, shape: &Type) {
        match &pattern.kind {
            TypedPatternKind::Bind(binder) => self.bind(binder, shape),
            TypedPatternKind::Variant(variant, parts) => {
                self.bind_parts(parts, self.holders.payloads(*variant), shape);
            }
            TypedPatternKind::Struct(owner, parts) => {
                self.bind_parts(parts, self.holders.fields(*owner), shape);
            }
            TypedPatternKind::Wildcard | TypedPatternKind::Literal(..) => {}
        }
    }

    fn bind_parts(
        &mut self,
        patterns: &[TypedPattern],
        declared: Option<DeclaredParts<'_>>,
        shape: &Type,
    ) {
        let parts = declared.map(|declared| declared.of_holder(shape));
        for (pattern, part) in patterns.iter().zip(parts.into_iter().flatten()) {
            self.bind_pattern(pattern, &part);
        }
    }

    pub(super) fn let_reach(&self, binder: &TypedBinder) -> TypeReach {
        if OpaqueTypes::new(self.program.declarations.types().rust_types()).is_opaque(&binder.ty) {
            TypeReach::Open
        } else {
            TypeReach::Let(binder.binding)
        }
    }
}
