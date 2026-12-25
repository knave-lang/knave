use std::rc::Rc;

use super::callee_signatures::CalleeSignatures;
use crate::ownership::CalledSignature;
use crate::types::{TypedExpr, TypedExprKind, TypedLambda, TypedLeaf};

pub enum KnownFunction<'e, 'p> {
    Signature(Rc<CalledSignature<'p>>),
    Closure(&'e TypedLambda),
}

pub struct FunctionChoices<'c, 'p> {
    signatures: &'c CalleeSignatures<'p>,
}

impl<'c, 'p> FunctionChoices<'c, 'p> {
    pub fn new(signatures: &'c CalleeSignatures<'p>) -> Self {
        Self { signatures }
    }

    pub fn of<'e>(&self, function: &'e TypedExpr) -> Option<Vec<KnownFunction<'e, 'p>>> {
        match &function.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(_) | TypedLeaf::Rust(_)) => {
                let signature = self.signatures.of(function)?;
                Some(vec![KnownFunction::Signature(signature)])
            }
            TypedExprKind::Fn(lambda) => Some(vec![KnownFunction::Closure(lambda)]),
            TypedExprKind::Borrow(_, function) => self.of(function),
            TypedExprKind::Control(control) => self.of_each(control.results()),
            TypedExprKind::Call(callee, _) => {
                self.of(TypedLambda::inlinable_literal(callee)?.body.tail()?)
            }
            TypedExprKind::Recur(_) => Some(Vec::new()),
            _ => None,
        }
    }

    fn of_each<'e>(&self, results: Vec<&'e TypedExpr>) -> Option<Vec<KnownFunction<'e, 'p>>> {
        let mut choices = Vec::new();
        for result in results {
            choices.extend(self.of(result)?);
        }
        Some(choices)
    }
}
