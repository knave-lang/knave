use std::rc::Rc;

use crate::ownership::TailLoop;
use crate::types::{Type, TypedArgument, TypedExpr, TypedLambda};

pub struct FunctionBody {
    tail_loop: Option<Rc<TailLoop>>,
    parameters: Rc<[Type]>,
    result: Type,
}

impl FunctionBody {
    pub fn of(lambda: &TypedLambda, ty: &Type, tail_loop: Option<TailLoop>) -> Self {
        let Type::Function(_, _, result) = ty else {
            unreachable!("a function literal has a function type")
        };
        Self {
            tail_loop: tail_loop.map(Rc::new),
            parameters: (lambda.params.iter())
                .map(|parameter| parameter.ty.clone())
                .collect(),
            result: (**result).clone(),
        }
    }

    pub fn result(&self) -> &Type {
        &self.result
    }

    pub fn parameters(&self) -> Rc<[Type]> {
        Rc::clone(&self.parameters)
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
