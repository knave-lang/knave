use std::collections::BTreeMap;

use super::body_builder::BodyBuilder;
use super::captured_place::CapturedPlace;
use super::changed_holdings::ChangedHoldings;
use super::held_value::HeldValue;
use super::holdings::{CapturedByACallback, Holdings};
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
        let held = places.merged(self.held_values(builder.changes()));
        Holdings::from(CapturedByACallback(held))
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

#[cfg(test)]
mod tests {
    use super::CapturedReads;
    use crate::core::ReferenceKind;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::body_builder::BodyBuilder;
    use crate::ownership::loans::captured_place::CapturedPlace;
    use crate::ownership::loans::lending::Lending;
    use crate::ownership::loans::loan_depth::LoanDepth;
    use crate::ownership::loans::loan_kind::LoanKind;
    use crate::ownership::loans::loan_place::LoanPlace;
    use crate::ownership::loans::loan_shapes::LoanShapes;
    use crate::ownership::loans::point_id::PointId;

    struct PlaceFixture {
        source: LambdaSource,
    }

    impl PlaceFixture {
        fn new() -> Self {
            Self {
                source: LambdaSource::new(
                    "(defn main ()\n  (local n 1)\n  (local first n)\n  (local second n)\n  (println first second))",
                ),
            }
        }

        fn read_by(&self, name: &str) -> CapturedReads {
            let read = self.source.bound(name);
            CapturedReads::of_place(CapturedPlace {
                lending: Lending::new(
                    LoanPlace::of(read).expect("a local is a place"),
                    <dyn LoanKind>::of(ReferenceKind::Shared),
                    read.span,
                ),
                depth: LoanDepth::TOP,
            })
        }

        fn loans_held_by(&self, reads: &CapturedReads) -> usize {
            let shapes = LoanShapes::new(self.source.program());
            let mut builder = BodyBuilder::from(&shapes);
            reads.held_at(PointId::ENTRY, &mut builder).loans().count()
        }
    }

    #[test]
    fn a_place_that_two_branches_return_from_one_read_is_one_loan() {
        let fixture = PlaceFixture::new();
        let once = fixture.read_by("first").merged(fixture.read_by("first"));
        assert_eq!(fixture.loans_held_by(&once), 1);
        let twice = fixture.read_by("first").merged(fixture.read_by("second"));
        assert_eq!(fixture.loans_held_by(&twice), 2);
    }
}
