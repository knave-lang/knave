use super::EnumTable;
use super::typed::{
    TypedArm, TypedBinder, TypedMatch, TypedPattern, TypedPatternKind, TypedProgram,
};
use crate::core::{BindingArena, BindingKind, VariantInfo};

impl TypedMatch {
    pub fn sole_sure_arm(&self, program: &TypedProgram) -> Option<&TypedArm> {
        let enums = program.declarations.types().enums();
        match self.arms.as_slice() {
            [arm] if arm.pattern.is_sure(&program.bindings, enums) => Some(arm),
            _ => None,
        }
    }
}

impl TypedPattern {
    pub fn is_sure(&self, bindings: &BindingArena, enums: &EnumTable) -> bool {
        match &self.kind {
            TypedPatternKind::Variant(binding, parts) => {
                let BindingKind::Variant(_, VariantInfo { owner, .. }) =
                    bindings.get(*binding).kind()
                else {
                    unreachable!("a typed variant pattern names a variant binding");
                };
                enums
                    .get(owner)
                    .is_some_and(|definition| definition.variants.len() == 1)
                    && parts.iter().all(|part| part.is_sure(bindings, enums))
            }
            TypedPatternKind::Struct(_, parts) => {
                parts.iter().all(|part| part.is_sure(bindings, enums))
            }
            TypedPatternKind::Literal(..) => false,
            TypedPatternKind::Wildcard | TypedPatternKind::Bind(_) => true,
        }
    }

    pub fn binders(&self) -> Vec<&TypedBinder> {
        match &self.kind {
            TypedPatternKind::Wildcard | TypedPatternKind::Literal(..) => Vec::new(),
            TypedPatternKind::Bind(binder) => vec![binder],
            TypedPatternKind::Variant(_, patterns) | TypedPatternKind::Struct(_, patterns) => {
                patterns.iter().flat_map(TypedPattern::binders).collect()
            }
        }
    }

    pub fn binders_mut(&mut self) -> Vec<&mut TypedBinder> {
        match &mut self.kind {
            TypedPatternKind::Wildcard | TypedPatternKind::Literal(..) => Vec::new(),
            TypedPatternKind::Bind(binder) => vec![binder],
            TypedPatternKind::Variant(_, patterns) | TypedPatternKind::Struct(_, patterns) => {
                patterns
                    .iter_mut()
                    .flat_map(TypedPattern::binders_mut)
                    .collect()
            }
        }
    }
}
