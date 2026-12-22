use rustc_hash::FxHashMap;

use super::declared_holders::DeclaredHolders;
use super::generic_function_local::GenericFunctionLocal;
use super::let_annotation::LetAnnotation;
use super::plan::EmitPlan;
use super::slot_entry::TypeReach;
use crate::core::BindingId;
use crate::types::{Type, TypedBinder, TypedExpr, TypedPattern, TypedPatternKind, TypedProgram};

pub(super) struct LocalSlots<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
    holders: DeclaredHolders<'a>,
    shapes: FxHashMap<BindingId, Type>,
}

impl<'a> LocalSlots<'a> {
    pub(super) fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self {
            program,
            plan,
            holders: DeclaredHolders::new(program),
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
                self.bind_parts(parts, self.holders.payload_of(*variant, shape));
            }
            TypedPatternKind::Struct(owner, parts) => {
                self.bind_parts(parts, self.holders.fields_of(*owner, shape));
            }
            TypedPatternKind::Wildcard | TypedPatternKind::Literal(..) => {}
        }
    }

    fn bind_parts(&mut self, patterns: &[TypedPattern], parts: Vec<Type>) {
        for (pattern, part) in patterns.iter().zip(parts) {
            self.bind_pattern(pattern, &part);
        }
    }

    pub(super) fn let_reach(&self, binder: &TypedBinder, value: &TypedExpr) -> TypeReach {
        let annotation = LetAnnotation::new(self.program);
        let written = GenericFunctionLocal::new(self.plan).annotated(binder, value);
        if annotation.is_emitted(&written) {
            TypeReach::Written
        } else if annotation.is_opaque(&binder.ty) {
            TypeReach::Open
        } else {
            TypeReach::Let(binder.binding)
        }
    }
}
