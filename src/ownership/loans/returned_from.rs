use super::absorbed_loans::AbsorbedLoans;
use super::layer_change::LayerChange;
use super::lent_lifetimes::LentLifetimes;
use super::lent_positions::LentPositions;
use super::loan_layer::LoanLayer;
use super::loan_shape::LoanShape;
use super::loan_shapes::LoanShapes;
use super::located_shapes::LocatedShapes;
use super::outliving_lifetimes::OutlivingLifetimes;
use crate::types::{GenericId, Lifetime, Type};

#[derive(Clone, Copy)]
pub struct ReturnedFrom<'w> {
    pub parameters: &'w [Type],
    pub parameter: &'w Type,
    pub argument: &'w Type,
    pub result: &'w Type,
    pub unnamed: UnnamedLoans,
    pub holder: ResultHolder,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum UnnamedLoans {
    Kept,
    KeptBeneath,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ResultHolder {
    Value,
    Iterator,
    Items,
}

impl ResultHolder {
    fn keeps_an_unnamed_lifetime(self) -> bool {
        self != Self::Items
    }

    fn keeps_an_unnamed_generic(self) -> bool {
        self == Self::Iterator
    }
}

impl LayerChange for ReturnedFrom<'_> {
    fn change(&self, layer: LoanLayer, shapes: &LoanShapes<'_>) -> Vec<LoanLayer> {
        self.returned(layer, shapes).unwrap_or_else(|| {
            let unnamed = self.unnamed(LoanLayer::from(layer.depths()));
            unnamed.into_iter().collect()
        })
    }
}

impl ReturnedFrom<'_> {
    fn returned(&self, layer: LoanLayer, shapes: &LoanShapes<'_>) -> Option<Vec<LoanLayer>> {
        let outliving = OutlivingLifetimes::eliding(Lifetime::Elided, shapes.parts())
            .within(self.parameters.iter().chain([self.result]));
        let absorbed: Vec<AbsorbedLoans<'_>> = LocatedShapes::new(shapes)
            .of(layer, self.argument)?
            .iter()
            .map(|shape| {
                AbsorbedLoans::eliding(Lifetime::Elided, shapes.parts()).of(self.parameter, shape)
            })
            .collect::<Option<_>>()?;
        let unnamed = self.unnamed(LoanLayer::from(layer.depths()));
        let returned = absorbed.iter().flat_map(|absorbed| {
            let lifetimes = self
                .named_by_lifetimes(absorbed.lifetimes_kept_by(&outliving), shapes)
                .map(|named| named.or(unnamed.filter(|_| self.holder.keeps_an_unnamed_lifetime())));
            let generics = self
                .named_by_generics(absorbed.generics(), shapes)
                .map(|named| named.or(unnamed.filter(|_| self.holder.keeps_an_unnamed_generic())));
            lifetimes.chain(generics).flatten()
        });
        Some(returned.collect())
    }

    fn named_by_lifetimes(
        &self,
        lifetimes: Vec<Lifetime>,
        shapes: &LoanShapes<'_>,
    ) -> impl Iterator<Item = Option<LoanLayer>> {
        lifetimes.into_iter().map(|lifetime| {
            let lent = LentLifetimes::Only(lifetime);
            self.named(&LentPositions::of_lifetimes(lent, Lifetime::Elided), shapes)
        })
    }

    fn named_by_generics(
        &self,
        generics: &[(GenericId, LoanShape)],
        shapes: &LoanShapes<'_>,
    ) -> impl Iterator<Item = Option<LoanLayer>> {
        generics.iter().map(|(generic, shape)| {
            self.named(&LentPositions::of_generic(*generic, shape.clone()), shapes)
        })
    }

    fn named(&self, lent: &LentPositions, shapes: &LoanShapes<'_>) -> Option<LoanLayer> {
        shapes.layer_of(shapes.of_type(self.result, lent))
    }

    fn unnamed(&self, layer: LoanLayer) -> Option<LoanLayer> {
        match self.unnamed {
            UnnamedLoans::Kept => Some(layer),
            UnnamedLoans::KeptBeneath => layer.shifted(-1),
        }
    }
}
