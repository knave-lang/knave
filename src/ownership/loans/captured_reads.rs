use std::collections::BTreeMap;

use super::body_builder::BodyBuilder;
use super::captured_place::CapturedPlace;
use super::changed_holdings::ChangedHoldings;
use super::held_value::HeldValue;
use super::holdings::Holdings;
use super::item_moves::ItemMoves;
use super::kept_captures::KeptCaptures;
use super::layer_changes::LayerChanges;
use super::point_id::PointId;
use crate::core::BindingId;

#[derive(Clone, Default)]
pub struct CapturedReads {
    values: BTreeMap<BindingId, ItemMoves>,
    places: Vec<CapturedPlace>,
}

impl CapturedReads {
    pub fn of_value(value: BindingId, moves: ItemMoves) -> Self {
        Self {
            values: BTreeMap::from([(value, moves)]),
            ..Self::default()
        }
    }

    pub fn of_place(place: CapturedPlace) -> Self {
        Self {
            places: vec![place],
            ..Self::default()
        }
    }

    pub fn merged(mut self, other: Self) -> Self {
        for (value, moves) in other.values {
            let known = self.values.remove(&value).unwrap_or_default();
            self.values.insert(value, known.merged(moves));
        }
        for place in other.places {
            if !self.places.contains(&place) {
                self.places.push(place);
            }
        }
        self
    }

    pub fn held_at(&self, point: PointId, builder: &mut BodyBuilder<'_>) -> Holdings {
        let places = self.held_places(point, builder);
        places.merged(self.held_values(builder.changes()))
    }

    fn held_places(&self, point: PointId, builder: &mut BodyBuilder<'_>) -> Holdings {
        let mut lender = builder.lender(point);
        self.places
            .iter()
            .map(|place| place.held(point, &mut lender))
            .fold(Holdings::default(), Holdings::merged)
    }

    fn held_values(&self, changes: &mut LayerChanges<'_>) -> Holdings {
        self.values
            .iter()
            .map(|(value, moves)| {
                let held = Holdings::from(HeldValue::of(*value)).narrowed(KeptCaptures::Nothing);
                ChangedHoldings::new(held, changes).by(moves.clone())
            })
            .fold(Holdings::default(), Holdings::merged)
    }
}
