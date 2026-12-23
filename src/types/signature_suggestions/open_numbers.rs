use rustc_hash::FxHashMap;

use super::open_number::OpenNumber;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::{TypedControl, TypedExpr, TypedExprKind, TypedLeaf};

pub(in crate::types) struct OpenNumbers<'a> {
    written: Option<OpenNumber<'a>>,
    matched: Vec<OpenNumber<'a>>,
}

impl<'a> OpenNumbers<'a> {
    pub(in crate::types) fn held_by(expr: &'a TypedExpr) -> Self {
        Self {
            written: Self::written_in(expr),
            matched: Self::matched_in(expr),
        }
    }

    pub(in crate::types) fn without(mut self, decided: &FxHashMap<GenericId, Type>) -> Self {
        let is_open = |number: &OpenNumber<'a>| !decided.contains_key(&number.generic());
        self.written = self.written.filter(is_open);
        self.matched.retain(is_open);
        self
    }

    pub(in crate::types) fn all(&self) -> impl Iterator<Item = OpenNumber<'a>> {
        self.written.iter().chain(&self.matched).copied()
    }

    pub(in crate::types) fn fit_a_type_parameter(
        &self,
        fits: impl Fn(OpenNumber<'a>) -> bool,
    ) -> bool {
        self.matched.is_empty() && self.written.is_none_or(fits)
    }

    fn written_in(expr: &'a TypedExpr) -> Option<OpenNumber<'a>> {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Literal(literal)) => {
                OpenNumber::of(literal, &expr.ty, expr.span)
            }
            _ => None,
        }
    }

    fn matched_in(expr: &'a TypedExpr) -> Vec<OpenNumber<'a>> {
        let TypedExprKind::Control(TypedControl::Match(matched)) = &expr.kind else {
            return Vec::new();
        };
        (matched.arms.iter())
            .flat_map(|arm| arm.pattern.literals())
            .filter_map(|(literal, ty)| OpenNumber::of(literal, ty, expr.span))
            .collect()
    }
}
