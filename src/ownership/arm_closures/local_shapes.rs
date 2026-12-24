use std::mem;

use rustc_hash::FxHashMap;

use super::closure_identity::ClosureIdentity;
use super::closure_shape::ClosureShape;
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
        if Self::fills_a_gap(earlier, shape) {
            *earlier = Self::filled(earlier, shape);
            self.grew = true;
        }
    }

    pub fn of(&self, local: BindingId) -> ClosureShape<'p> {
        let bound = self.bound.get(&local).unwrap_or(&ClosureShape::Unknown);
        (self.assigned.get(&local))
            .map_or_else(|| bound.clone(), |assigned| Self::filled(bound, assigned))
    }

    pub fn take_growth(&mut self) -> bool {
        mem::take(&mut self.grew)
    }

    fn fills_a_gap(shape: &ClosureShape<'p>, filler: &ClosureShape<'p>) -> bool {
        match (shape, filler) {
            (ClosureShape::Unknown, filler) => filler.is_known(),
            (ClosureShape::Holder(owner, parts), ClosureShape::Holder(..)) => (parts.iter())
                .zip(filler.parts_of(*owner))
                .any(|(part, filler)| Self::fills_a_gap(part, filler)),
            _ => false,
        }
    }

    fn filled(shape: &ClosureShape<'p>, filler: &ClosureShape<'p>) -> ClosureShape<'p> {
        match (shape, filler) {
            (ClosureShape::Unknown, filler) => filler.clone(),
            (ClosureShape::Holder(owner, parts), ClosureShape::Holder(..)) => {
                let pairs = parts.iter().zip(filler.parts_of(*owner));
                let parts = pairs.map(|(part, filler)| Self::filled(part, filler));
                ClosureShape::holder(*owner, parts.collect())
            }
            _ => shape.clone(),
        }
    }
}
