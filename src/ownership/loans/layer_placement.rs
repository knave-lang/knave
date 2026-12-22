use std::cmp::Reverse;

use super::loan_depth::LoanDepth;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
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

    pub fn referent(self) -> Self {
        let offset = self.offset - 1;
        Self {
            offset,
            shallowest: self.shallowest.max(LoanDepth::first_kept_by(offset)),
            ..self
        }
    }

    pub fn outermost(self) -> Option<Self> {
        LoanDepth::TOP.shifted(-self.offset).map(|top| Self {
            deepest: self.deepest.min(top),
            ..self
        })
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

    #[test]
    fn a_value_held_within_places_each_layer_one_deeper_and_its_referent_one_higher() {
        let unmoved = LayerPlacement::UNMOVED;
        assert_eq!(
            unmoved.within().placed(LoanDepth::TOP),
            Some(LoanDepth::at(1))
        );
        assert_eq!(
            unmoved.referent().placed(LoanDepth::at(1)),
            Some(LoanDepth::TOP)
        );
        assert_eq!(unmoved.referent().placed(LoanDepth::TOP), None);
    }

    #[test]
    fn the_outermost_places_only_the_layer_at_the_top() {
        let outermost = LayerPlacement::UNMOVED
            .referent()
            .outermost()
            .expect("the referent has a top layer");
        assert_eq!(outermost.placed(LoanDepth::TOP), None);
        assert_eq!(outermost.placed(LoanDepth::at(1)), Some(LoanDepth::TOP));
        assert_eq!(outermost.placed(LoanDepth::at(2)), None);
    }

    #[test]
    fn a_layer_that_a_referent_drops_stays_dropped_when_the_value_is_held_within() {
        let placement = LayerPlacement::UNMOVED.referent().within();
        assert_eq!(placement.placed(LoanDepth::TOP), None);
        assert_eq!(placement.placed(LoanDepth::at(1)), Some(LoanDepth::at(1)));
        assert_eq!(
            LayerPlacement::UNMOVED.within().referent(),
            LayerPlacement::UNMOVED
        );
    }

    #[test]
    fn a_placement_that_drops_fewer_layers_reaches_further() {
        let unmoved = LayerPlacement::UNMOVED;
        assert!(unmoved.reach() > unmoved.referent().reach());
        assert!(unmoved.reach() > unmoved.referent().within().reach());
    }

    #[test]
    fn a_value_held_within_has_no_layer_at_the_top() {
        assert_eq!(LayerPlacement::UNMOVED.within().outermost(), None);
    }
}
