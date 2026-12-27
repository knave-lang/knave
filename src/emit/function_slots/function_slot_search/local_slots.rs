use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::emit::function_slots::declared_slots::DeclaredSlots;
use crate::emit::function_slots::slot_entry::TypeReach;
use crate::emit::function_slots::slot_view::SlotView;
use crate::emit::plan::EmitPlan;
use crate::emit::unnamed_closures::UnnamedClosures;
use crate::types::{
    DeclaredHolders, OpaqueTypes, Type, TypedBinder, TypedExpr, TypedPattern, TypedPatternKind,
    TypedProgram,
};

pub(super) struct LocalSlots<'a> {
    program: &'a TypedProgram,
    holders: DeclaredHolders<'a>,
    closures: UnnamedClosures<'a>,
    shapes: FxHashMap<BindingId, Type>,
}

impl<'a> LocalSlots<'a> {
    pub(super) fn new(
        program: &'a TypedProgram,
        plan: &'a EmitPlan<'a>,
        definition: &'a TypedExpr,
    ) -> Self {
        Self {
            program,
            holders: DeclaredHolders::new(program.declarations.types(), &program.bindings),
            closures: UnnamedClosures::new(program, plan).within(definition),
            shapes: FxHashMap::default(),
        }
    }

    pub(super) fn get(&self, local: BindingId) -> Option<&Type> {
        self.shapes.get(&local)
    }

    pub(super) fn bind(&mut self, binder: &TypedBinder, shape: &Type) {
        self.shapes.insert(binder.binding, shape.clone());
    }

    pub(super) fn bind_pattern(
        &mut self,
        pattern: &TypedPattern,
        shape: &Type,
        slots: &mut DeclaredSlots<'_>,
    ) {
        match &pattern.kind {
            TypedPatternKind::Bind(binder) => self.bind(binder, shape),
            TypedPatternKind::Variant(variant, parts) => {
                let declared = slots.of(self.holders.payloads(*variant), shape);
                self.bind_parts(parts, declared, slots);
            }
            TypedPatternKind::Struct(owner, parts) => {
                let declared = slots.of(self.holders.fields(*owner), shape);
                self.bind_parts(parts, declared, slots);
            }
            TypedPatternKind::Wildcard | TypedPatternKind::Literal(..) => {}
        }
    }

    fn bind_parts(
        &mut self,
        patterns: &[TypedPattern],
        parts: Vec<Type>,
        slots: &mut DeclaredSlots<'_>,
    ) {
        for (pattern, part) in patterns.iter().zip(parts) {
            let part = if pattern.boxed {
                SlotView::element(&part, 1)
            } else {
                part
            };
            self.bind_pattern(pattern, &part, slots);
        }
    }

    pub(super) fn written_type(&mut self, binder: &TypedBinder, value: &TypedExpr) -> Option<Type> {
        (binder.ty.holds_function())
            .then(|| self.closures.written_type(binder, value))
            .flatten()
    }

    pub(super) fn let_reach(&self, binder: &TypedBinder) -> TypeReach {
        if OpaqueTypes::new(self.program.declarations.types().rust_types()).is_opaque(&binder.ty) {
            TypeReach::Open
        } else {
            TypeReach::Let(binder.binding)
        }
    }
}
