use super::declarations::Declarations;
use super::ty::{Bound, Type};

pub(super) struct BoxedObjectBounds<'d> {
    declarations: &'d Declarations,
}

impl<'d> BoxedObjectBounds<'d> {
    pub(super) fn of(declarations: &'d Declarations) -> Self {
        Self { declarations }
    }

    pub(super) fn meets(&self, implementor: &Type, bound: &Bound) -> bool {
        let inclusions = self.declarations.traits().table.inclusions();
        (self.declarations.types().boxed_object(implementor))
            .is_some_and(|object| inclusions.is_met_by(bound.binding, object))
    }
}
