use crate::core::{ClosureKind, ReferenceKind, TypeExpr, TypeExprKind};
use crate::source::Span;
use crate::types::PastedType;

pub struct WrittenType {
    pasted: PastedType,
    expr: TypeExpr,
}

impl WrittenType {
    pub fn hole(span: Span) -> Self {
        Self {
            pasted: PastedType::hole(),
            expr: TypeExpr::new(TypeExprKind::Hole, span),
        }
    }

    pub fn borrow(kind: ReferenceKind, span: Span) -> Self {
        let lent = Self::hole(span);
        Self {
            pasted: lent.pasted.borrowed(kind),
            expr: TypeExpr::new(
                TypeExprKind::Reference(kind, None, Box::new(lent.expr)),
                span,
            ),
        }
    }

    pub fn function(kind: ClosureKind, parameters: Vec<Self>, span: Span) -> Self {
        let result = Self::hole(span);
        let (pasted, types): (Vec<PastedType>, Vec<TypeExpr>) = (parameters
            .into_iter()
            .map(|taken| (taken.pasted, taken.expr)))
        .unzip();
        Self {
            pasted: PastedType::function(kind, &pasted, &result.pasted),
            expr: TypeExpr::new(
                TypeExprKind::Function(kind, types, Box::new(result.expr)),
                span,
            ),
        }
    }

    pub fn pasted(&self) -> &PastedType {
        &self.pasted
    }

    pub fn into_expr(self) -> TypeExpr {
        self.expr
    }
}
