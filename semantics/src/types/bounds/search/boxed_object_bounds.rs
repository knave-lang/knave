use crate::core::BindingId;
use crate::types::declarations::Declarations;
use crate::types::ty::{Bound, Type};

pub(in crate::types) struct BoxedObjectBounds<'d> {
    declarations: &'d Declarations,
}

impl<'d> BoxedObjectBounds<'d> {
    pub(in crate::types) fn of(declarations: &'d Declarations) -> Self {
        Self { declarations }
    }

    pub(in crate::types) fn meets(&self, implementor: &Type, bound: &Bound) -> bool {
        self.object_meeting(implementor, bound.binding).is_some()
    }

    pub(in crate::types) fn object_meeting(
        &self,
        implementor: &Type,
        trait_binding: BindingId,
    ) -> Option<BindingId> {
        let inclusions = self.declarations.traits().table.inclusions();
        (self.declarations.types().boxed_object(implementor))
            .filter(|object| inclusions.is_met_by(trait_binding, *object))
    }
}
