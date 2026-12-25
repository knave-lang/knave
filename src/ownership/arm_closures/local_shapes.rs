use std::mem;

use rustc_hash::FxHashMap;

use super::closure_identity::ClosureIdentity;
use super::closure_shape::ClosureShape;
use super::shape_pair::ShapePair;
use crate::core::BindingId;
use crate::types::{Type, TypedBinder};

#[derive(Default)]
pub struct LocalShapes<'p> {
    bound: FxHashMap<BindingId, ClosureShape<'p>>,
    assigned: FxHashMap<BindingId, ClosureShape<'p>>,
    grew: bool,
}

impl<'p> LocalShapes<'p> {
    pub fn bind(&mut self, binder: &TypedBinder, shape: ClosureShape<'p>) {
        if shape.is_known() {
            self.bound.insert(binder.binding, shape);
        }
    }

    pub fn bind_part(&mut self, binder: &TypedBinder, part: ClosureShape<'p>) {
        let shape = if Self::borrows_a_function(&binder.ty) {
            ClosureShape::Function(ClosureIdentity::BorrowedFunction)
        } else {
            part
        };
        self.bind(binder, shape);
    }

    fn borrows_a_function(ty: &Type) -> bool {
        ty.is_reference() && matches!(ty.referent(), Type::Function(..))
    }

    pub fn assign(&mut self, local: BindingId, shape: &ClosureShape<'p>) {
        let earlier = (self.assigned.entry(local)).or_insert(ClosureShape::Unknown);
        if let Some(filled) = ShapePair::new(earlier, shape).filled() {
            *earlier = filled;
            self.grew = true;
        }
    }

    pub fn of(&self, local: BindingId) -> ClosureShape<'p> {
        let shape_in = |shapes: &FxHashMap<BindingId, ClosureShape<'p>>| {
            shapes.get(&local).cloned().unwrap_or(ClosureShape::Unknown)
        };
        let bound = shape_in(&self.bound);
        (ShapePair::new(&bound, &shape_in(&self.assigned)).filled()).unwrap_or(bound)
    }

    pub fn take_growth(&mut self) -> bool {
        mem::take(&mut self.grew)
    }
}
