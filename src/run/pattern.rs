use super::frame::Frame;
use super::value::{Place, Value};

pub enum Pattern {
    Wildcard,
    Kept(usize),
    Referred(usize),
    Literal(Value),
    Record(RecordPattern),
    Followed(Box<Pattern>),
}

pub struct RecordPattern {
    pub variant: usize,
    pub parts: Vec<Pattern>,
}

pub enum Matched {
    Held(Value),
    Placed(Place),
}

impl Pattern {
    pub fn matches(&self, matched: &Matched, frame: &mut Frame) -> bool {
        match self {
            Self::Wildcard => true,
            Self::Kept(slot) => {
                frame.bind(*slot, matched.value());
                true
            }
            Self::Referred(slot) => {
                frame.bind(*slot, Value::Reference(matched.place()));
                true
            }
            Self::Literal(literal) => matched.value().is_same_literal(literal),
            Self::Record(record) => record.matches(matched, frame),
            Self::Followed(referent) => {
                referent.matches(&Matched::Placed(matched.value().into_place()), frame)
            }
        }
    }
}

impl RecordPattern {
    fn matches(&self, matched: &Matched, frame: &mut Frame) -> bool {
        matched.value().as_record().variant == self.variant
            && (self.parts.iter().enumerate())
                .all(|(part, pattern)| pattern.matches(&matched.part(part), frame))
    }
}

impl Matched {
    fn value(&self) -> Value {
        match self {
            Self::Held(value) => value.clone(),
            Self::Placed(place) => place.read(),
        }
    }

    fn place(&self) -> Place {
        match self {
            Self::Held(_) => unreachable!("a pattern borrows a part of a borrowed value only"),
            Self::Placed(place) => place.clone(),
        }
    }

    fn part(&self, part: usize) -> Self {
        match self {
            Self::Held(value) => Self::Held(value.part(part)),
            Self::Placed(place) => Self::Placed(place.part(part)),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::{Matched, Pattern, RecordPattern};
    use crate::run::frame::Frame;
    use crate::run::value::{Place, Value};

    struct PatternFixture;

    impl PatternFixture {
        const SECOND_VARIANT: usize = 1;

        fn holding(part: Pattern) -> Pattern {
            Pattern::Record(RecordPattern {
                variant: Self::SECOND_VARIANT,
                parts: vec![part],
            })
        }

        fn record(part: Value) -> Value {
            Value::record(Self::SECOND_VARIANT, vec![part])
        }

        fn matched() -> Matched {
            Matched::Held(Self::record(Value::Bool(true)))
        }
    }

    #[test]
    fn a_record_pattern_takes_its_variant_alone() {
        let mut frame = Frame::new(1);
        let pattern = PatternFixture::holding(Pattern::Kept(0));
        assert!(pattern.matches(&PatternFixture::matched(), &mut frame));
        assert!(matches!(frame.value(0), Value::Bool(true)));
        let other = Value::record(Value::FIRST_VARIANT, vec![Value::Bool(true)]);
        assert!(!pattern.matches(&Matched::Held(other), &mut frame));
    }

    #[test]
    fn a_literal_part_decides_the_match() {
        let mut frame = Frame::new(0);
        let taken = PatternFixture::holding(Pattern::Literal(Value::Bool(true)));
        let refused = PatternFixture::holding(Pattern::Literal(Value::Bool(false)));
        assert!(taken.matches(&PatternFixture::matched(), &mut frame));
        assert!(!refused.matches(&PatternFixture::matched(), &mut frame));
        assert!(Pattern::Wildcard.matches(&Matched::Held(Value::Unit), &mut frame));
    }

    #[test]
    fn a_referred_part_of_a_followed_value_writes_the_matched_value() {
        let mut frame = Frame::new(1);
        let cell = PatternFixture::record(Value::Bool(true)).into_cell();
        let matched = Value::Reference(Place::of_cell(Rc::clone(&cell)));
        let pattern = Pattern::Followed(Box::new(PatternFixture::holding(Pattern::Referred(0))));
        assert!(pattern.matches(&Matched::Held(matched), &mut frame));
        frame.value(0).into_place().write(Value::Bool(false));
        assert!(matches!(cell.borrow().part(0), Value::Bool(false)));
    }

    #[test]
    fn a_kept_part_keeps_the_reference_that_it_holds() {
        let mut frame = Frame::new(1);
        let owner = Value::Bool(true).into_cell();
        let part = Value::Reference(Place::of_cell(Rc::clone(&owner)));
        let matched = Matched::Held(PatternFixture::record(part));
        assert!(PatternFixture::holding(Pattern::Kept(0)).matches(&matched, &mut frame));
        frame.value(0).into_place().write(Value::Bool(false));
        assert!(matches!(&*owner.borrow(), Value::Bool(false)));
    }
}
