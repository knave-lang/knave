use super::carried_type::CarriedType;
use super::passing_path::PassingPath;
use super::passing_step::PassingStep;
use super::type_carrier::TypeCarrier;
use crate::core::BindingId;
use crate::types::ty::Type;

#[derive(Clone)]
pub(in crate::types) struct TypeOrigin {
    pub(in crate::types) ty: Type,
    pub(in crate::types) carried: CarriedType,
    pub(in crate::types) function: BindingId,
    pub(in crate::types) path: PassingPath,
}

impl TypeOrigin {
    pub(super) fn through(&self, step: PassingStep) -> Self {
        Self {
            path: self.path.followed_by(step),
            ..self.clone()
        }
    }

    pub(in crate::types) fn precedes(&self, other: &Self) -> bool {
        self.rank() < other.rank()
    }

    fn rank(&self) -> (bool, usize, usize, bool) {
        let is_default = self.carried.carrier == TypeCarrier::Default;
        let place = self.carried.place;
        let passes_no_local = (self.path.last()).is_some_and(|step| step.local.is_none());
        (
            is_default,
            place.source().index(),
            place.range().start,
            passes_no_local,
        )
    }
}
