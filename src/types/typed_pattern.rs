use super::EnumTable;
use super::ty::Type;
use super::typed::{
    TypedArm, TypedBinder, TypedMatch, TypedPattern, TypedPatternKind, TypedProgram,
};
use crate::core::{BindingArena, BindingKind, VariantInfo};
use crate::source::Span;

impl TypedPattern {
    pub fn sole_sure_arm<'e>(
        matched: &'e TypedMatch,
        program: &TypedProgram,
    ) -> Option<&'e TypedArm> {
        let enums = program.declarations.types().enums();
        match matched.arms.as_slice() {
            [arm] if arm.pattern.is_sure(&program.bindings, enums) => Some(arm),
            _ => None,
        }
    }

    pub fn is_the_sole_name(matched: &TypedMatch) -> bool {
        matches!(matched.arms.as_slice(), [arm] if arm.pattern.is_name())
    }

    pub fn is_name(&self) -> bool {
        matches!(self.kind, TypedPatternKind::Bind(_))
    }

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

    pub(super) fn literal_types_mut(&mut self) -> Vec<(Span, &mut Type)> {
        match &mut self.kind {
            TypedPatternKind::Wildcard | TypedPatternKind::Bind(_) => Vec::new(),
            TypedPatternKind::Literal(_, ty) => vec![(self.span, ty)],
            TypedPatternKind::Variant(_, patterns) | TypedPatternKind::Struct(_, patterns) => {
                (patterns.iter_mut())
                    .flat_map(TypedPattern::literal_types_mut)
                    .collect()
            }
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
