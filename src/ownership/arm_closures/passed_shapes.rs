use super::closure_shape::ClosureShape;
use crate::types::{PassedCall, Type, TypedExpr};

pub struct PassedShapes<'c, 'p> {
    call: PassedCall<'c>,
    shapes: Vec<ClosureShape<'p>>,
}

impl<'c, 'p> PassedShapes<'c, 'p> {
    pub fn new(call: PassedCall<'c>, shapes: Vec<ClosureShape<'p>>) -> Self {
        Self { call, shapes }
    }

    pub fn callee_type(&self) -> &'c Type {
        &self.call.callee.ty
    }

    pub fn shapes(&self) -> &[ClosureShape<'p>] {
        &self.shapes
    }

    pub fn at(&self, position: usize) -> Option<(&'c TypedExpr, &ClosureShape<'p>)> {
        let argument = self.call.arguments.get(position)?;
        Some((&argument.value, self.shapes.get(position)?))
    }
}
