use std::rc::Rc;

use super::ty::Type;
use super::typed::{Borrow, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};
use crate::core::{ClosureKind, RustTemplate, TypeExpr, TypeExprKind};
use crate::source::Span;

pub struct RustLeaf {
    text: String,
}

impl RustLeaf {
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into() }
    }

    pub fn typed(self, ty: Type, span: Span) -> TypedExpr {
        let template = RustTemplate {
            template: Rc::from(self.text),
            type_expr: TypeExpr::new(TypeExprKind::Hole, span),
            clauses: Vec::new(),
        };
        TypedExpr {
            kind: TypedExprKind::Leaf(TypedLeaf::Rust(Rc::new(template))),
            ty,
            span,
        }
    }

    pub fn called_with(self, argument: TypedExpr, result: Type) -> TypedExpr {
        let span = argument.span;
        let callee_type = Type::Function(
            ClosureKind::Fn,
            vec![argument.ty.clone()],
            Box::new(result.clone()),
        );
        let argument = TypedArgument {
            value: argument,
            borrow: Borrow::None,
        };
        TypedExpr {
            kind: TypedExprKind::Call(Box::new(self.typed(callee_type, span)), vec![argument]),
            ty: result,
            span,
        }
    }
}
