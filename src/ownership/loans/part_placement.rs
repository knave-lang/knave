use super::value_part::ValuePart;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PartPlacement {
    taken: ValuePart,
    put: ValuePart,
    reach: Reach,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Reach {
    EachInnerPart,
    AllAsOne,
    OnlyWhatIsInside,
}

impl PartPlacement {
    pub const UNMOVED: Self = Self::moving(ValuePart::WHOLE, ValuePart::WHOLE);
    pub const COMPUTING: Self = Self::spread(ValuePart::WHOLE, ValuePart::COMPUTING);

    pub const fn moving(taken: ValuePart, put: ValuePart) -> Self {
        Self {
            taken,
            put,
            reach: Reach::EachInnerPart,
        }
    }

    pub const fn spread(taken: ValuePart, put: ValuePart) -> Self {
        Self {
            taken,
            put,
            reach: Reach::AllAsOne,
        }
    }

    pub const fn gathering(part: ValuePart) -> Self {
        Self {
            taken: part,
            put: part,
            reach: Reach::OnlyWhatIsInside,
        }
    }

    pub fn placed(self, part: ValuePart) -> Option<ValuePart> {
        (self.after(Self::spread(ValuePart::WHOLE, part))).map(|placed| placed.put)
    }

    pub fn after(self, source: Self) -> Option<Self> {
        if self.only_computes() || source.only_computes() {
            return Some(Self::spread(source.taken, ValuePart::COMPUTING));
        }
        if let Some(inner) = source.put.behind(self.taken) {
            return Some(if self.reach == Reach::EachInnerPart {
                Self {
                    put: self.put.then(inner),
                    ..source
                }
            } else {
                Self::spread(source.taken, self.put)
            });
        }
        let deeper = self.taken.behind(source.put)?;
        if source.reach == Reach::EachInnerPart {
            return Some(Self {
                taken: source.taken.then(deeper),
                ..self
            });
        }
        (self.reach != Reach::OnlyWhatIsInside).then(|| Self::spread(source.taken, self.put))
    }

    pub fn taken(self) -> ValuePart {
        self.taken
    }

    pub fn only_computes(self) -> bool {
        self.put == ValuePart::COMPUTING
    }
}

#[cfg(test)]
mod tests {
    use super::PartPlacement;
    use crate::ownership::loans::value_part::ValuePart;

    struct PlacementFixture;

    impl PlacementFixture {
        const LEFT: usize = 0;
        const RIGHT: usize = 1;

        fn part(position: usize) -> ValuePart {
            ValuePart::WHOLE.at(position)
        }

        fn read_of(position: usize) -> PartPlacement {
            PartPlacement::moving(Self::part(position), ValuePart::WHOLE)
        }

        fn build_at(position: usize) -> PartPlacement {
            PartPlacement::moving(ValuePart::WHOLE, Self::part(position))
        }
    }

    #[test]
    fn a_read_of_one_part_leaves_out_the_other() {
        let left = PlacementFixture::read_of(PlacementFixture::LEFT);
        let nested = PlacementFixture::part(PlacementFixture::LEFT).at(PlacementFixture::RIGHT);
        assert_eq!(
            left.placed(nested),
            Some(PlacementFixture::part(PlacementFixture::RIGHT))
        );
        assert_eq!(
            left.placed(PlacementFixture::part(PlacementFixture::RIGHT)),
            None
        );
    }

    #[test]
    fn what_is_gathered_at_a_part_leaves_out_what_the_whole_holds() {
        let left = PlacementFixture::part(PlacementFixture::LEFT);
        let gathered = PartPlacement::gathering(left);
        assert_eq!(
            gathered.placed(left.at(PlacementFixture::RIGHT)),
            Some(left)
        );
        assert_eq!(gathered.placed(ValuePart::WHOLE), None);
        assert_eq!(gathered.after(PartPlacement::UNMOVED), Some(gathered));
    }

    #[test]
    fn a_read_of_one_part_keeps_what_the_whole_holds() {
        let left = PlacementFixture::read_of(PlacementFixture::LEFT);
        assert_eq!(left.placed(ValuePart::WHOLE), Some(ValuePart::WHOLE));
    }

    #[test]
    fn a_read_after_a_build_finds_only_the_part_that_was_built_there() {
        let built = PlacementFixture::build_at(PlacementFixture::LEFT);
        let left = PlacementFixture::read_of(PlacementFixture::LEFT);
        let right = PlacementFixture::read_of(PlacementFixture::RIGHT);
        assert_eq!(left.after(built), Some(PartPlacement::UNMOVED));
        assert_eq!(right.after(built), None);
    }

    #[test]
    fn a_read_of_a_part_inside_what_was_read_takes_the_deeper_part() {
        let left = PlacementFixture::read_of(PlacementFixture::LEFT);
        let inner = PlacementFixture::read_of(PlacementFixture::RIGHT);
        assert_eq!(
            inner.after(left),
            Some(PartPlacement::moving(
                PlacementFixture::part(PlacementFixture::LEFT).at(PlacementFixture::RIGHT),
                ValuePart::WHOLE
            ))
        );
    }

    #[test]
    fn a_spread_value_loses_the_parts_inside_it() {
        let spread = PartPlacement::spread(ValuePart::WHOLE, ValuePart::WHOLE);
        let left = PlacementFixture::read_of(PlacementFixture::LEFT);
        let build = PlacementFixture::build_at(PlacementFixture::RIGHT);
        let right = PlacementFixture::part(PlacementFixture::RIGHT);
        assert_eq!(spread.placed(right), Some(ValuePart::WHOLE));
        assert_eq!(left.after(spread), Some(spread));
        assert_eq!(
            spread.after(build),
            Some(PartPlacement::spread(ValuePart::WHOLE, ValuePart::WHOLE))
        );
    }

    #[test]
    fn what_only_computes_stays_so_in_every_part() {
        let left = PlacementFixture::read_of(PlacementFixture::LEFT);
        assert_eq!(
            left.placed(ValuePart::COMPUTING),
            Some(ValuePart::COMPUTING)
        );
        assert!(
            left.after(PartPlacement::COMPUTING)
                .is_some_and(PartPlacement::only_computes)
        );
        assert!(
            PartPlacement::COMPUTING
                .after(left)
                .is_some_and(PartPlacement::only_computes)
        );
    }
}
