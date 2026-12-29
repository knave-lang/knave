use super::declarations::Declarations;
use super::ty::{Bound, Type};
use crate::core::BindingId;

pub(super) struct BoxedObjectBounds<'d> {
    declarations: &'d Declarations,
}

impl<'d> BoxedObjectBounds<'d> {
    pub(super) fn of(declarations: &'d Declarations) -> Self {
        Self { declarations }
    }

    pub(super) fn meets(&self, implementor: &Type, bound: &Bound) -> bool {
        self.object_meeting(implementor, bound.binding).is_some()
    }

    pub(super) fn object_meeting(
        &self,
        implementor: &Type,
        trait_binding: BindingId,
    ) -> Option<BindingId> {
        let inclusions = self.declarations.traits().table.inclusions();
        (self.declarations.types().boxed_object(implementor))
            .filter(|object| inclusions.is_met_by(trait_binding, *object))
    }
}
