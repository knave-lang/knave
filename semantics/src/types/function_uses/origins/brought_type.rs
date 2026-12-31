use super::carried_type::CarriedType;
use super::passing_path::PassingPath;
use super::passing_step::PassingStep;
use crate::core::BindingId;
use crate::types::ty::Type;

#[derive(Clone)]
pub(in crate::types) struct BroughtType {
    ty: Type,
    carried: CarriedType,
    function: BindingId,
    path: PassingPath,
}

impl BroughtType {
    pub(super) fn to(function: BindingId, ty: Type, carried: CarriedType) -> Self {
        Self {
            ty,
            carried,
            function,
            path: PassingPath::default(),
        }
    }

    pub(super) fn through(&self, step: PassingStep) -> Self {
        Self {
            path: self.path.followed_by(step),
            ..self.clone()
        }
    }

    pub(super) fn precedes(&self, other: &Self) -> bool {
        self.rank() < other.rank()
    }

    fn rank(&self) -> (usize, usize, bool) {
        let place = self.carried.place;
        let passes_no_local = (self.path.last()).is_some_and(|step| step.local.is_none());
        (place.source().index(), place.range().start, passes_no_local)
    }

    pub(in crate::types) fn ty(&self) -> &Type {
        &self.ty
    }

    pub(in crate::types) fn carried(&self) -> &CarriedType {
        &self.carried
    }

    pub(in crate::types) fn function(&self) -> BindingId {
        self.function
    }

    pub(in crate::types) fn path(&self) -> &PassingPath {
        &self.path
    }
}
