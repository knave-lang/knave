use std::rc::Rc;

pub use self::template_leaf::TemplateLeaf;
use crate::core::{ClosureKind, RustTemplate, TextOrigin, TypeExpr, TypeExprKind};
use crate::source::Span;
use crate::types::ty::Type;
use crate::types::typed::{Borrow, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

mod template_leaf;

pub struct RustLeaf {
    text: String,
    leaf: fn(Rc<RustTemplate>) -> TemplateLeaf,
}

impl RustLeaf {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            leaf: TemplateLeaf::from,
        }
    }

    pub fn owner_block(text: impl Into<String>) -> Self {
        Self {
            leaf: TemplateLeaf::owner_block,
            ..Self::new(text)
        }
    }

    pub fn typed(self, ty: Type, span: Span) -> TypedExpr {
        let template = RustTemplate {
            template: Rc::from(self.text),
            type_expr: TypeExpr::new(TypeExprKind::Hole, span),
            clauses: Vec::new(),
            lent: None,
            native: None,
            origin: TextOrigin::Embedded,
        };
        TypedExpr {
            kind: TypedExprKind::Leaf(TypedLeaf::Rust((self.leaf)(Rc::new(template)))),
            ty,
            span,
        }
    }

    pub fn called_with(self, argument: TypedExpr, result: Type) -> TypedExpr {
        let span = argument.span;
        self.called_with_all(vec![argument], result, span)
    }

    pub fn called_with_all(self, arguments: Vec<TypedExpr>, result: Type, span: Span) -> TypedExpr {
        let parameters = arguments
            .iter()
            .map(|argument| argument.ty.clone())
            .collect();
        let callee_type = Type::Function(ClosureKind::Fn, parameters, Box::new(result.clone()));
        let arguments = arguments
            .into_iter()
            .map(|value| TypedArgument {
                value,
                borrow: Borrow::None,
            })
            .collect::<Vec<_>>();
        TypedExpr {
            kind: TypedExprKind::Call(Box::new(self.typed(callee_type, span)), arguments.into()),
            ty: result,
            span,
        }
    }
}
