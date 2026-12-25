use std::ops::BitAnd;

use super::certainty::Certainty;
use super::held_through::HeldThrough;
use super::held_until::HeldUntil;
use super::item_source::ItemSource;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LayerMarks {
    pub certainty: Certainty,
    pub until: HeldUntil,
    pub through: HeldThrough,
    pub source: ItemSource,
}

impl LayerMarks {
    pub const NONE: Self = Self {
        certainty: Certainty::Certain,
        until: HeldUntil::Dropped,
        through: HeldThrough::Value,
        source: ItemSource::Unknown,
    };

    pub fn place_the_loan(self) -> bool {
        self.through == HeldThrough::Value || self.certainty != Certainty::InOneOfSeveralParts
    }

    pub fn may_reach_the_caller(self) -> bool {
        let is_a_part_of_an_unnamed_field = self.certainty == Certainty::InOneOfSeveralParts
            && self.source == ItemSource::StoredUnnamedField;
        !is_a_part_of_an_unnamed_field && (self.place_the_loan() || self.source.is_named())
    }

    pub fn return_a_temporary(self) -> bool {
        self.certainty == Certainty::Certain || self.source.is_named()
    }
}

impl BitAnd for LayerMarks {
    type Output = Self;

    fn bitand(self, later: Self) -> Self {
        Self {
            certainty: self.certainty & later.certainty,
            until: self.until.max(later.until),
            through: self.through.max(later.through),
            source: self.source.then(later.source),
        }
    }
}

impl From<Certainty> for LayerMarks {
    fn from(certainty: Certainty) -> Self {
        Self {
            certainty,
            ..Self::NONE
        }
    }
}

impl From<HeldUntil> for LayerMarks {
    fn from(until: HeldUntil) -> Self {
        Self {
            until,
            ..Self::NONE
        }
    }
}

impl From<HeldThrough> for LayerMarks {
    fn from(through: HeldThrough) -> Self {
        Self {
            through,
            ..Self::NONE
        }
    }
}

impl From<ItemSource> for LayerMarks {
    fn from(source: ItemSource) -> Self {
        Self {
            source,
            ..Self::NONE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::LayerMarks;
    use crate::ownership::loans::certainty::Certainty;
    use crate::ownership::loans::held_through::HeldThrough;
    use crate::ownership::loans::held_until::HeldUntil;
    use crate::ownership::loans::item_source::ItemSource;

    #[test]
    fn a_capture_that_one_of_several_parts_holds_places_no_loan() {
        let captured = LayerMarks::from(HeldThrough::CallbackCapture);
        let in_a_part = LayerMarks::from(Certainty::InOneOfSeveralParts);
        assert!(captured.place_the_loan());
        assert!(in_a_part.place_the_loan());
        assert!((captured & Certainty::Possible.into()).place_the_loan());
        assert!(!(captured & in_a_part).place_the_loan());
    }

    #[test]
    fn a_capture_read_out_of_one_part_of_a_named_collections_items_only_reaches_the_caller() {
        let in_a_part = LayerMarks::from(HeldThrough::CallbackCapture)
            & LayerMarks::from(Certainty::InOneOfSeveralParts);
        assert!(!in_a_part.may_reach_the_caller());
        let read_from_a_name = in_a_part & ItemSource::NamedCollection.into();
        assert!(read_from_a_name.may_reach_the_caller());
        assert!(!read_from_a_name.place_the_loan());
    }

    #[test]
    fn a_returned_temporary_is_certain_or_read_out_of_a_named_collection() {
        for certainty in Certainty::EVERY {
            let marks = LayerMarks::from(certainty);
            let read_from_a_name = marks & ItemSource::NamedCollection.into();
            assert_eq!(marks.return_a_temporary(), certainty == Certainty::Certain);
            assert!(read_from_a_name.return_a_temporary());
        }
    }

    #[test]
    fn joined_marks_keep_each_mark_of_either_side() {
        let every_mark = LayerMarks {
            certainty: Certainty::Possible,
            until: HeldUntil::ItemsRead,
            through: HeldThrough::CallbackCapture,
            source: ItemSource::NamedCollection,
        };
        let joined = LayerMarks::from(Certainty::Possible)
            & LayerMarks::from(HeldUntil::ItemsRead)
            & LayerMarks::from(HeldThrough::CallbackCapture)
            & LayerMarks::from(ItemSource::NamedCollection);
        assert_eq!(joined, every_mark);
        assert_eq!(LayerMarks::NONE & every_mark, every_mark);
        assert_eq!(every_mark & LayerMarks::NONE, every_mark);
    }

    #[test]
    fn only_a_certain_loan_of_a_stored_unnamed_field_reaches_the_caller() {
        let stored = LayerMarks::from(ItemSource::StoredUnnamedField);
        let in_a_part = LayerMarks::from(Certainty::InOneOfSeveralParts);
        assert!(stored.may_reach_the_caller());
        assert!(in_a_part.may_reach_the_caller());
        assert!(!(stored & in_a_part).may_reach_the_caller());
    }
}
