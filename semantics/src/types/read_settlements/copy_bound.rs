use crate::core::CopyTrait;
use crate::types::ty::{Bound, GenericParam};
use crate::types::typed::TypedProgram;

pub(super) struct CopyBound(Bound);

impl CopyBound {
    pub(super) fn of(program: &TypedProgram) -> Option<Self> {
        let copy = (program.declarations.traits().table()).with_paths(&[CopyTrait::PATH]);
        copy.first().map(|binding| Self(Bound::plain(*binding)))
    }

    pub(super) fn add_to(&self, param: &mut GenericParam) {
        let mut bounds = param.bounds.iter();
        if !bounds.any(|bound| bound.binding == self.0.binding) {
            param.bounds.push(self.0.clone());
        }
    }
}
