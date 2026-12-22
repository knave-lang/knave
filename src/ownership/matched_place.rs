use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{TypedMatch, TypedPattern, TypedPatternKind};

pub struct MatchedPlace<'m> {
    matched: &'m TypedMatch,
}

impl<'m> MatchedPlace<'m> {
    pub fn of(matched: &'m TypedMatch) -> Self {
        Self { matched }
    }

    pub fn tests_the_variant(&self) -> bool {
        let variants: FxHashSet<BindingId> = self.patterns().filter_map(Self::variant).collect();
        variants.len() > 1 || self.tries_another_arm_after_a_whole_variant()
    }

    fn tries_another_arm_after_a_whole_variant(&self) -> bool {
        let last = self.matched.arms.len().saturating_sub(1);
        self.patterns().take(last).any(|pattern| {
            matches!(&pattern.kind, TypedPatternKind::Variant(_, parts) if parts.iter().all(Self::accepts_any_value))
        })
    }

    fn patterns(&self) -> impl Iterator<Item = &'m TypedPattern> + use<'m> {
        self.matched.arms.iter().map(|arm| &arm.pattern)
    }

    fn variant(pattern: &TypedPattern) -> Option<BindingId> {
        match pattern.kind {
            TypedPatternKind::Variant(variant, _) => Some(variant),
            _ => None,
        }
    }

    fn accepts_any_value(part: &TypedPattern) -> bool {
        matches!(
            part.kind,
            TypedPatternKind::Wildcard | TypedPatternKind::Bind(_)
        )
    }
}
