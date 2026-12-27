use std::ops::BitAnd;

use super::certainty::Certainty;
use super::held_through::HeldThrough;
use super::held_until::HeldUntil;
use super::item_source::ItemSource;
use super::kept_captures::KeptCaptures;
use super::outer_reference::OuterReference;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LayerMarks {
    certainty: Certainty,
    until: HeldUntil,
    through: HeldThrough,
    source: ItemSource,
    outer: OuterReference,
}

impl LayerMarks {
    pub const NONE: Self = Self {
        certainty: Certainty::Certain,
        until: HeldUntil::Dropped,
        through: HeldThrough::Value,
        source: ItemSource::Unknown,
        outer: OuterReference::Kept,
    };

    pub fn place_the_loan(self) -> bool {
        self.through == HeldThrough::Value || self.certainty != Certainty::InOneOfSeveralParts
    }

    pub fn return_a_temporary(self) -> bool {
        self.outer == OuterReference::Kept
            && (self.certainty == Certainty::Certain || self.source.is_named())
    }

    pub fn outlast(self, kept: KeptCaptures) -> bool {
        self.until.outlasts(kept)
    }

    pub fn come_from_a_capture(self) -> bool {
        self.through == HeldThrough::CallbackCapture
    }

    pub fn source(self) -> ItemSource {
        self.source
    }

    pub fn of_a_moved_item(self) -> Self {
        Self::from(self.certainty) & Self::from(self.outer)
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
            outer: self.outer.max(later.outer),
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

impl From<OuterReference> for LayerMarks {
    fn from(outer: OuterReference) -> Self {
        Self {
            outer,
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
    use crate::ownership::loans::outer_reference::OuterReference;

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
    fn a_returned_temporary_is_certain_or_read_out_of_a_named_collection() {
        for certainty in [
            Certainty::Certain,
            Certainty::Possible,
            Certainty::InOneOfSeveralParts,
        ] {
            let marks = LayerMarks::from(certainty);
            let read_from_a_name = marks & ItemSource::NamedCollection.into();
            assert_eq!(marks.return_a_temporary(), certainty == Certainty::Certain);
            assert!(read_from_a_name.return_a_temporary());
        }
    }

    #[test]
    fn a_temporary_is_not_returned_through_a_copied_reference() {
        let copied = LayerMarks::from(OuterReference::CopiedAway);
        let read_from_a_name = copied & ItemSource::NamedCollection.into();
        assert!(!copied.return_a_temporary());
        assert!(!read_from_a_name.return_a_temporary());
        assert!(copied.place_the_loan());
    }

    #[test]
    fn a_moved_item_keeps_only_its_certainty_and_its_outer_reference() {
        let moved = LayerMarks::from(Certainty::Possible) & OuterReference::CopiedAway.into();
        let read = moved & HeldUntil::ItemsRead.into() & ItemSource::NamedCollection.into();
        assert_eq!(read.of_a_moved_item(), moved);
    }

    #[test]
    fn joined_marks_keep_each_mark_of_either_side() {
        let every_mark = LayerMarks {
            certainty: Certainty::Possible,
            until: HeldUntil::ItemsRead,
            through: HeldThrough::CallbackCapture,
            source: ItemSource::NamedCollection,
            outer: OuterReference::CopiedAway,
        };
        let joined = LayerMarks::from(Certainty::Possible)
            & LayerMarks::from(HeldUntil::ItemsRead)
            & LayerMarks::from(HeldThrough::CallbackCapture)
            & LayerMarks::from(ItemSource::NamedCollection)
            & LayerMarks::from(OuterReference::CopiedAway);
        assert_eq!(joined, every_mark);
        assert_eq!(LayerMarks::NONE & every_mark, every_mark);
        assert_eq!(every_mark & LayerMarks::NONE, every_mark);
    }
}
