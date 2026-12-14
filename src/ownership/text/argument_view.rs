use std::rc::Rc;

use crate::core::RustTemplate;
use crate::types::{Borrow, TextViewRow, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Clone, Debug)]
pub struct ArgumentView {
    position: usize,
    template: Rc<RustTemplate>,
    scheme: Type,
    borrow: Borrow,
}

impl ArgumentView {
    pub fn new(position: usize, row: &TextViewRow, borrow: Borrow) -> Self {
        Self {
            position,
            template: Rc::clone(row.template()),
            scheme: row.scheme().clone(),
            borrow,
        }
    }

    pub fn template(&self) -> (&Rc<RustTemplate>, &Type) {
        (&self.template, &self.scheme)
    }

    pub fn place(&self, arguments: &mut [TypedArgument]) {
        let argument = &mut arguments[self.position];
        let Type::Function(_, _, view) = &self.scheme else {
            unreachable!("a text view's scheme is a function")
        };
        let lent = argument.value.clone();
        let span = lent.span;
        let callee = TypedExpr {
            kind: TypedExprKind::Leaf(TypedLeaf::Rust(Rc::clone(&self.template))),
            ty: self.scheme.clone(),
            span,
        };
        let lent = TypedArgument {
            value: lent,
            borrow: Borrow::None,
        };
        argument.value = TypedExpr {
            kind: TypedExprKind::Call(Box::new(callee), vec![lent]),
            ty: (**view).clone(),
            span,
        };
        argument.borrow = self.borrow;
    }
}
