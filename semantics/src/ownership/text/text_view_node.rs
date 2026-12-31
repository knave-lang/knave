use std::rc::Rc;

use crate::core::{PrimitiveType, RustTemplate};
use crate::types::{Borrow, TextViewRow, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Clone, Debug)]
pub struct TextViewNode {
    template: Rc<RustTemplate>,
    scheme: Type,
    view: Type,
}

impl TextViewNode {
    pub fn new(row: &TextViewRow) -> Self {
        Self {
            template: Rc::clone(row.template()),
            scheme: row.scheme().clone(),
            view: row.view().clone(),
        }
    }

    pub fn template(&self) -> &Rc<RustTemplate> {
        &self.template
    }

    pub fn scheme(&self) -> &Type {
        &self.scheme
    }

    pub fn viewing(&self, lent: TypedExpr) -> TypedExpr {
        if matches!(lent.kind, TypedExprKind::Recur(_)) {
            return TypedExpr {
                ty: self.view.clone(),
                ..lent
            };
        }
        let span = lent.span;
        let callee = TypedExpr {
            kind: TypedExprKind::Leaf(TypedLeaf::Rust(Rc::clone(&self.template).into())),
            ty: self.scheme.clone(),
            span,
        };
        let lent = TypedArgument {
            borrow: Self::lent_borrow(&lent),
            value: lent,
        };
        TypedExpr {
            kind: TypedExprKind::Call(Box::new(callee), vec![lent].into()),
            ty: self.view.clone(),
            span,
        }
    }

    fn lent_borrow(lent: &TypedExpr) -> Borrow {
        if lent.ty == Type::Primitive(PrimitiveType::String) {
            Borrow::Shared
        } else {
            Borrow::None
        }
    }
}
