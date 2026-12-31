use super::typed::{TypedBinder, TypedPattern, TypedPatternKind};
use crate::core::{BindingArena, BindingKind, Literal, VariantInfo};
use crate::source::Span;
use crate::types::EnumTable;
use crate::types::literal_ranges::WrittenNumber;
use crate::types::ty::Type;

impl TypedPattern {
    pub fn name(&self) -> Option<&TypedBinder> {
        match &self.kind {
            TypedPatternKind::Bind(binder) => Some(binder),
            _ => None,
        }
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

    pub(in crate::types) fn literal_types_mut(&mut self) -> Vec<(Span, &mut Type)> {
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

    pub(in crate::types) fn visit_numbers<'p>(&'p self, visit: &mut impl FnMut(WrittenNumber<'p>)) {
        match &self.kind {
            TypedPatternKind::Literal(Literal::Number(number), ty) => visit(WrittenNumber {
                number,
                ty,
                span: self.span,
            }),
            TypedPatternKind::Variant(_, patterns) | TypedPatternKind::Struct(_, patterns) => {
                for pattern in patterns {
                    pattern.visit_numbers(visit);
                }
            }
            _ => {}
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
