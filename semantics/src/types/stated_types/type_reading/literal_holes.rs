use crate::source::Span;
use crate::types::stated_types::holes::{OpenTypes, TypeHoles};
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

#[derive(Default)]
pub(super) struct LiteralHoles {
    open: Vec<OpenLiteral>,
}

struct OpenLiteral {
    span: Span,
    ty: Type,
    hole: Type,
}

impl LiteralHoles {
    pub(super) fn hole_for(&mut self, literal: &TypedExpr, holes: &mut TypeHoles) -> Type {
        let hole = holes.hole();
        self.open.push(OpenLiteral {
            span: literal.span,
            ty: literal.ty.clone(),
            hole: hole.clone(),
        });
        hole
    }

    pub(super) fn settle_with_defaults(self, open: &mut OpenTypes) -> Vec<Span> {
        let mut settled = Vec::new();
        open.links.follow(&mut open.holes);
        for literal in self.open {
            if !open.holes.is_filled(&literal.hole) {
                open.holes.meet(&literal.hole, &literal.ty);
                open.links.follow(&mut open.holes);
                settled.push(literal.span);
            }
        }
        settled
    }
}
