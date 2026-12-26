use std::rc::Rc;

use crate::ownership::TailLoop;
use crate::types::{Type, TypedArgument, TypedExpr};

pub struct FunctionBody {
    tail_loop: Option<Rc<TailLoop>>,
    result: Type,
}

impl FunctionBody {
    pub fn of(ty: &Type, tail_loop: Option<TailLoop>) -> Self {
        let Type::Function(_, _, result) = ty else {
            unreachable!("a function literal has a function type")
        };
        Self {
            tail_loop: tail_loop.map(Rc::new),
            result: (**result).clone(),
        }
    }

    pub fn result(&self) -> &Type {
        &self.result
    }

    pub fn recurrence<'e>(
        &self,
        expr: &'e TypedExpr,
    ) -> Option<(Rc<TailLoop>, &'e [TypedArgument])> {
        let tail_loop = self.tail_loop.as_ref()?;
        let arguments = tail_loop.recurrence(expr)?;
        Some((Rc::clone(tail_loop), arguments))
    }
}
