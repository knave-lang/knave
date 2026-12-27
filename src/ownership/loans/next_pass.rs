use super::access::Change;
use super::body_builder::BodyBuilder;
use super::loan_place::LoanPlace;
use super::place_access::PlaceAccess;
use super::point_id::PointId;
use crate::types::{TypedArgument, TypedBinder};

pub struct NextPass<'w> {
    parameters: &'w [TypedBinder],
    arguments: &'w [TypedArgument],
}

impl<'w> NextPass<'w> {
    pub fn new(parameters: &'w [TypedBinder], arguments: &'w [TypedArgument]) -> Self {
        Self {
            parameters,
            arguments,
        }
    }

    pub fn change_parameters_after(&self, builder: &mut BodyBuilder<'_>, at: PointId) -> PointId {
        let point = builder.join(&[at]);
        for (parameter, argument) in self.changed() {
            let place = LoanPlace::whole(parameter.binding);
            let change = PlaceAccess::new(place, &Change, argument.value.span);
            builder.lender(point).access(change);
        }
        point
    }

    pub fn keeps(&self, position: usize) -> bool {
        (self
            .parameters
            .get(position)
            .zip(self.arguments.get(position)))
        .is_some_and(|(parameter, argument)| argument.passes_local(parameter.binding))
    }

    fn changed(&self) -> impl Iterator<Item = (&'w TypedBinder, &'w TypedArgument)> {
        (self.parameters.iter().zip(self.arguments).enumerate())
            .filter(|(position, (parameter, _))| {
                !parameter.ty.is_reference() && !self.keeps(*position)
            })
            .map(|(_, passed)| passed)
    }
}
