use super::absorbed_loans::AbsorbedLoans;
use super::layer_change::LayerChange;
use super::lent_lifetimes::LentLifetimes;
use super::lent_positions::LentPositions;
use super::loan_layer::LoanLayer;
use super::loan_shapes::LoanShapes;
use super::located_shapes::LocatedShapes;
use super::outliving_lifetimes::OutlivingLifetimes;
use crate::types::{Lifetime, Type};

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

impl LayerChange for ReturnedFrom<'_> {
    fn change(&self, layer: LoanLayer, shapes: &LoanShapes<'_>) -> Vec<LoanLayer> {
        self.returned(layer, shapes)
            .unwrap_or_else(|| self.unnamed(LoanLayer::from(layer.depths())))
    }
}

impl ReturnedFrom<'_> {
    fn returned(&self, layer: LoanLayer, shapes: &LoanShapes<'_>) -> Option<Vec<LoanLayer>> {
        let outliving = OutlivingLifetimes::eliding(Lifetime::Elided, shapes.parts())
            .within(self.parameters.iter().chain([self.result]));
        let mut returned = Vec::new();
        for shape in LocatedShapes::new(shapes).of(layer, self.argument)? {
            let absorbed = AbsorbedLoans::eliding(Lifetime::Elided, shapes.parts())
                .of(self.parameter, &shape)?;
            for lifetime in absorbed.lifetimes_kept_by(&outliving) {
                let lent =
                    LentPositions::of_lifetimes(LentLifetimes::Only(lifetime), Lifetime::Elided);
                match shapes.layer_of(shapes.of_type(self.result, &lent)) {
                    Some(named) => returned.push(named),
                    None if self.holder == ResultHolder::Items => {}
                    None => returned.extend(self.unnamed(LoanLayer::from(layer.depths()))),
                }
            }
            for (generic, shape) in absorbed.generics() {
                let lent = LentPositions::of_generic(*generic, shape.clone());
                match shapes.layer_of(shapes.of_type(self.result, &lent)) {
                    Some(named) => returned.push(named),
                    None if self.holder != ResultHolder::Iterator => {}
                    None => returned.extend(self.unnamed(LoanLayer::from(layer.depths()))),
                }
            }
        }
        Some(returned)
    }

    fn unnamed(&self, layer: LoanLayer) -> Vec<LoanLayer> {
        match self.unnamed {
            UnnamedLoans::Kept => vec![layer],
            UnnamedLoans::KeptBeneath => layer.shifted(-1).into_iter().collect(),
        }
    }
}
