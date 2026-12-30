use crate::core::{ClosureKind, ReferenceKind, TypeExpr, TypeExprKind};
use crate::source::Span;

pub struct WrittenType {
    pub text: String,
    pub expr: TypeExpr,
}

impl WrittenType {
    pub fn hole(span: Span) -> Self {
        Self {
            text: "_".to_owned(),
            expr: TypeExpr::new(TypeExprKind::Hole, span),
        }
    }

    pub fn borrow(kind: ReferenceKind, span: Span) -> Self {
        let lent = Self::hole(span);
        Self {
            text: format!("({} {})", kind.keyword(), lent.text),
            expr: TypeExpr::new(
                TypeExprKind::Reference(kind, None, Box::new(lent.expr)),
                span,
            ),
        }
    }

    pub fn function(kind: ClosureKind, parameters: Vec<Self>, span: Span) -> Self {
        let result = Self::hole(span);
        let (texts, types): (Vec<String>, Vec<TypeExpr>) =
            (parameters.into_iter().map(|taken| (taken.text, taken.expr))).unzip();
        Self {
            text: format!("({} ({}) {})", kind.name(), texts.join(" "), result.text),
            expr: TypeExpr::new(
                TypeExprKind::Function(kind, types, Box::new(result.expr)),
                span,
            ),
        }
    }
}
