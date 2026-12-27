use super::layer_change::LayerChange;
use super::lent_lifetimes::LentLifetimes;
use super::lent_positions::LentPositions;
use super::loan_layer::LoanLayer;
use super::loan_shapes::LoanShapes;
use crate::types::{Lifetime, Type};

pub struct LentAtEveryLayer<'w> {
    ty: &'w Type,
}

impl<'w> LentAtEveryLayer<'w> {
    pub fn of(ty: &'w Type) -> Self {
        Self { ty }
    }
}

impl LayerChange for LentAtEveryLayer<'_> {
    fn change(&self, layer: LoanLayer, shapes: &LoanShapes<'_>) -> Vec<LoanLayer> {
        let every = LentPositions::of_lifetimes(LentLifetimes::Every, Lifetime::Elided);
        let every_layer = shapes.layer_of(shapes.of_type(self.ty, &every));
        vec![every_layer.unwrap_or(layer)]
    }
}
