use std::ops::BitAnd;

use super::certainty::Certainty;
use super::held_through::HeldThrough;
use super::held_until::HeldUntil;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LayerMarks {
    pub certainty: Certainty,
    pub until: HeldUntil,
    pub through: HeldThrough,
}

impl LayerMarks {
    pub const NONE: Self = Self {
        certainty: Certainty::Certain,
        until: HeldUntil::Dropped,
        through: HeldThrough::Value,
    };

    pub fn place_the_loan(self) -> bool {
        self.through == HeldThrough::Value || self.certainty != Certainty::InOneOfSeveralParts
    }
}

impl BitAnd for LayerMarks {
    type Output = Self;

    fn bitand(self, other: Self) -> Self {
        Self {
            certainty: self.certainty & other.certainty,
            until: self.until.max(other.until),
            through: self.through.max(other.through),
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

#[cfg(test)]
mod tests {
    use super::LayerMarks;
    use crate::ownership::loans::certainty::Certainty;
    use crate::ownership::loans::held_through::HeldThrough;
    use crate::ownership::loans::held_until::HeldUntil;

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
    fn joined_marks_keep_each_mark_of_either_side() {
        let every_mark = LayerMarks {
            certainty: Certainty::Possible,
            until: HeldUntil::ItemsRead,
            through: HeldThrough::CallbackCapture,
        };
        let joined = LayerMarks::from(Certainty::Possible)
            & LayerMarks::from(HeldUntil::ItemsRead)
            & LayerMarks::from(HeldThrough::CallbackCapture);
        assert_eq!(joined, every_mark);
        assert_eq!(LayerMarks::NONE & every_mark, every_mark);
        assert_eq!(every_mark & LayerMarks::NONE, every_mark);
    }
}
