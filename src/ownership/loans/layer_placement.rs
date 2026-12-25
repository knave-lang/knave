use std::cmp::Reverse;

use super::loan_depth::LoanDepth;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LayerPlacement {
    offset: isize,
    shallowest: LoanDepth,
    deepest: LoanDepth,
}

impl LayerPlacement {
    pub const UNMOVED: Self = Self {
        offset: 0,
        shallowest: LoanDepth::TOP,
        deepest: LoanDepth::DEEPEST,
    };

    pub fn within(self) -> Self {
        Self {
            offset: self.offset + 1,
            ..self
        }
    }

    pub fn referent(self) -> Option<Self> {
        let offset = self.offset - 1;
        Self {
            offset,
            shallowest: self.shallowest.max(LoanDepth::first_kept_by(offset)),
            ..self
        }
        .unless_empty()
    }

    pub fn outermost(self) -> Option<Self> {
        let top = LoanDepth::TOP.shifted(-self.offset)?;
        Self {
            deepest: self.deepest.min(top),
            ..self
        }
        .unless_empty()
    }

    pub fn after(self, first: Self) -> Option<Self> {
        let taken = |depth: LoanDepth| depth.shifted(-first.offset).unwrap_or(LoanDepth::TOP);
        Self {
            offset: first.offset + self.offset,
            shallowest: first.shallowest.max(taken(self.shallowest)),
            deepest: first.deepest.min(taken(self.deepest)),
        }
        .unless_empty()
    }

    pub fn takes_one_layer(self) -> bool {
        self.shallowest == self.deepest
    }

    fn unless_empty(self) -> Option<Self> {
        (self.shallowest <= self.deepest).then_some(self)
    }

    pub fn reach(self) -> impl Ord {
        (self.offset, Reverse(self.shallowest), self.deepest)
    }

    pub fn placed(self, layer: LoanDepth) -> Option<LoanDepth> {
        Some(layer)
            .filter(|layer| (self.shallowest..=self.deepest).contains(layer))
            .and_then(|layer| layer.shifted(self.offset))
    }
}

#[cfg(test)]
mod tests {
    use super::LayerPlacement;
    use crate::ownership::loans::loan_depth::LoanDepth;

    struct PlacementFixture;

    impl PlacementFixture {
        fn referent() -> LayerPlacement {
            LayerPlacement::UNMOVED
                .referent()
                .expect("a referent keeps the deeper layers")
        }
    }

    #[test]
    fn a_value_held_within_places_each_layer_one_deeper_and_its_referent_one_higher() {
        let unmoved = LayerPlacement::UNMOVED;
        let referent = PlacementFixture::referent();
        assert_eq!(
            unmoved.within().placed(LoanDepth::TOP),
            Some(LoanDepth::at(1))
        );
        assert_eq!(referent.placed(LoanDepth::at(1)), Some(LoanDepth::TOP));
        assert_eq!(referent.placed(LoanDepth::TOP), None);
    }

    #[test]
    fn the_outermost_places_only_the_layer_at_the_top() {
        let outermost = PlacementFixture::referent()
            .outermost()
            .expect("the referent has a top layer");
        assert_eq!(outermost.placed(LoanDepth::TOP), None);
        assert_eq!(outermost.placed(LoanDepth::at(1)), Some(LoanDepth::TOP));
        assert_eq!(outermost.placed(LoanDepth::at(2)), None);
    }

    #[test]
    fn a_layer_that_a_referent_drops_stays_dropped_when_the_value_is_held_within() {
        let placement = PlacementFixture::referent().within();
        assert_eq!(placement.placed(LoanDepth::TOP), None);
        assert_eq!(placement.placed(LoanDepth::at(1)), Some(LoanDepth::at(1)));
        assert_eq!(
            LayerPlacement::UNMOVED.within().referent(),
            Some(LayerPlacement::UNMOVED)
        );
    }

    #[test]
    fn a_placement_that_drops_fewer_layers_reaches_further() {
        let unmoved = LayerPlacement::UNMOVED;
        let referent = PlacementFixture::referent();
        assert!(unmoved.reach() > referent.reach());
        assert!(unmoved.reach() > referent.within().reach());
    }

    #[test]
    fn a_value_held_within_has_no_layer_at_the_top() {
        assert_eq!(LayerPlacement::UNMOVED.within().outermost(), None);
    }

    #[test]
    fn a_referent_held_within_has_no_layer_at_the_top() {
        assert_eq!(PlacementFixture::referent().within().outermost(), None);
    }

    #[test]
    fn the_outermost_layer_has_no_referent() {
        let outermost = LayerPlacement::UNMOVED
            .outermost()
            .expect("an unmoved value has a top layer");
        assert_eq!(outermost.referent(), None);
    }

    #[test]
    fn layers_moved_twice_are_the_layers_that_both_moves_take() {
        let referent = LayerPlacement::UNMOVED.referent().unwrap();
        let outermost = LayerPlacement::UNMOVED.outermost().unwrap();
        let read = outermost.after(referent).unwrap();
        assert!(read.takes_one_layer());
        assert_eq!(read.placed(LoanDepth::at(1)), Some(LoanDepth::TOP));
        assert_eq!(read.placed(LoanDepth::TOP), None);
        assert_eq!(read.placed(LoanDepth::at(2)), None);
    }
}
