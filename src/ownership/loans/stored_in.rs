use super::absorbed_loans::AbsorbedLoans;
use super::declared_part::DeclaredPart;
use super::declared_shape::DeclaredShape;
use super::layer_change::LayerChange;
use super::lent_lifetimes::LentLifetimes;
use super::loan_layer::LoanLayer;
use super::loan_shape::LoanShape;
use super::loan_shapes::LoanShapes;
use super::located_shapes::LocatedShapes;
use super::outliving_lifetimes::OutlivingLifetimes;
use crate::types::{GenericId, Lifetime, Type};

pub struct StoredIn<'w> {
    part: DeclaredPart<'w>,
    value: &'w Type,
}

impl<'w> StoredIn<'w> {
    pub fn new(part: DeclaredPart<'w>, value: &'w Type) -> Self {
        Self { part, value }
    }
}

impl LayerChange for StoredIn<'_> {
    fn change(&self, layer: LoanLayer, shapes: &LoanShapes<'_>) -> Vec<LoanLayer> {
        self.stored(layer, shapes).unwrap_or_else(|| vec![layer])
    }
}

impl StoredIn<'_> {
    fn stored(&self, layer: LoanLayer, shapes: &LoanShapes<'_>) -> Option<Vec<LoanLayer>> {
        let owner = self.part.owner();
        let elided = shapes.parts().lifetimes(owner).elided();
        let parts = shapes.parts().of_owner(owner);
        let outliving = OutlivingLifetimes::eliding(elided, shapes.parts())
            .within(parts.iter().map(|part| part.ty()));
        let mut stored = Vec::new();
        for shape in LocatedShapes::new(shapes).of(layer, self.value)? {
            let absorbed =
                AbsorbedLoans::eliding(elided, shapes.parts()).of(self.part.ty(), &shape)?;
            let lifetimes = absorbed
                .lifetimes_kept_by(&outliving)
                .into_iter()
                .map(|lifetime| self.holding_lifetime(lifetime, shapes));
            let generics = absorbed
                .generics()
                .iter()
                .map(|(generic, shape)| self.holding_argument(*generic, shape, shapes));
            stored.extend(
                lifetimes
                    .chain(generics)
                    .map(LoanShape::declared)
                    .filter_map(|shape| shapes.layer_of(shape)),
            );
        }
        Some(stored)
    }

    fn holding_lifetime(
        &self,
        lifetime: Lifetime,
        shapes: &LoanShapes<'_>,
    ) -> DeclaredShape<LoanShape> {
        let parameters = shapes
            .parts()
            .type_parameters(self.part.owner())
            .unwrap_or_default();
        DeclaredShape {
            owner: self.part.owner(),
            lent: LentLifetimes::Only(lifetime),
            arguments: vec![LoanShape::Free; parameters.len()],
        }
    }

    fn holding_argument(
        &self,
        generic: GenericId,
        shape: &LoanShape,
        shapes: &LoanShapes<'_>,
    ) -> DeclaredShape<LoanShape> {
        let parameters = shapes
            .parts()
            .type_parameters(self.part.owner())
            .unwrap_or_default();
        let arguments = parameters
            .iter()
            .map(|parameter| {
                if parameter.id == generic {
                    shape.clone()
                } else {
                    LoanShape::Free
                }
            })
            .collect();
        DeclaredShape {
            owner: self.part.owner(),
            lent: LentLifetimes::None,
            arguments,
        }
    }
}
