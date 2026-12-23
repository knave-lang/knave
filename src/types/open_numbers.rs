use super::ty::{GenericId, Type};
use super::typed::{TypedControl, TypedExpr, TypedExprKind, TypedLeaf};
use crate::core::Literal;
use crate::reader::NumberValue;

#[derive(Clone, Copy)]
pub(super) struct OpenNumber<'a> {
    pub(super) generic: GenericId,
    pub(super) value: &'a NumberValue,
}

impl<'a> OpenNumber<'a> {
    fn of(literal: &'a Literal, ty: &Type) -> Option<Self> {
        match (literal, ty) {
            (Literal::Number(number), Type::Generic(generic)) => Some(Self {
                generic: *generic,
                value: number.value(),
            }),
            _ => None,
        }
    }
}

pub(super) struct OpenNumbers<'a> {
    written: Option<OpenNumber<'a>>,
    matched: Vec<OpenNumber<'a>>,
}

impl<'a> OpenNumbers<'a> {
    pub(super) fn held_by(expr: &'a TypedExpr) -> Self {
        Self {
            written: Self::written_in(expr),
            matched: Self::matched_in(expr),
        }
    }

    pub(super) fn all(&self) -> impl Iterator<Item = OpenNumber<'a>> {
        self.written.iter().chain(&self.matched).copied()
    }

    pub(super) fn fit_a_type_parameter(&self, fits: impl Fn(OpenNumber<'a>) -> bool) -> bool {
        self.matched.is_empty() && self.written.is_none_or(fits)
    }

    fn written_in(expr: &'a TypedExpr) -> Option<OpenNumber<'a>> {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Literal(literal)) => OpenNumber::of(literal, &expr.ty),
            _ => None,
        }
    }

    fn matched_in(expr: &'a TypedExpr) -> Vec<OpenNumber<'a>> {
        let TypedExprKind::Control(TypedControl::Match(matched)) = &expr.kind else {
            return Vec::new();
        };
        (matched.arms.iter())
            .flat_map(|arm| arm.pattern.literals())
            .filter_map(|(literal, ty)| OpenNumber::of(literal, ty))
            .collect()
    }
}
