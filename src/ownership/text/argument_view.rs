use std::rc::Rc;

use crate::core::RustTemplate;
use crate::types::{Borrow, TextViewRow, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Clone, Debug)]
pub struct ArgumentView {
    position: usize,
    template: Rc<RustTemplate>,
    scheme: Type,
    view: Type,
    borrow: Borrow,
}

impl ArgumentView {
    pub fn new(position: usize, row: &TextViewRow, borrow: Borrow) -> Self {
        Self {
            position,
            template: Rc::clone(row.template()),
            scheme: row.scheme().clone(),
            view: row.view().clone(),
            borrow,
        }
    }

    pub fn template(&self) -> &Rc<RustTemplate> {
        &self.template
    }

    pub fn scheme(&self) -> &Type {
        &self.scheme
    }

    pub fn place(&self, arguments: &mut [TypedArgument]) {
        let argument = &mut arguments[self.position];
        let lent = argument.value.clone();
        let span = lent.span;
        let callee = TypedExpr {
            kind: TypedExprKind::Leaf(TypedLeaf::Rust(Rc::clone(&self.template))),
            ty: self.scheme.clone(),
            span,
        };
        let lent = TypedArgument {
            borrow: Self::lent_borrow(&lent),
            value: lent,
        };
        argument.value = TypedExpr {
            kind: TypedExprKind::Call(Box::new(callee), vec![lent]),
            ty: self.view.clone(),
            span,
        };
        argument.borrow = self.borrow;
    }

    fn lent_borrow(lent: &TypedExpr) -> Borrow {
        if lent.ty.is_reference() {
            Borrow::None
        } else {
            Borrow::Shared
        }
    }
}
