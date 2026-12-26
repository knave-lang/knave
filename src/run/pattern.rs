use super::frame::Frame;
use super::value::Value;

pub enum Pattern {
    Wildcard,
    Copied(usize),
    Referred(usize),
    Literal(Value),
    Record(RecordPattern),
}

pub struct RecordPattern {
    pub variant: usize,
    pub parts: Vec<Pattern>,
}

impl Pattern {
    pub fn matches(&self, value: Value, frame: &mut Frame) -> bool {
        match self {
            Self::Wildcard => true,
            Self::Copied(slot) => {
                frame.bind(*slot, value.through_references());
                true
            }
            Self::Referred(slot) => {
                frame.bind(*slot, value);
                true
            }
            Self::Literal(literal) => value.through_references().is_same_literal(literal),
            Self::Record(record) => record.matches(&value, frame),
        }
    }
}

impl RecordPattern {
    fn matches(&self, value: &Value, frame: &mut Frame) -> bool {
        let is_variant = value.clone().through_references().as_record().variant == self.variant;
        is_variant
            && (self.parts.iter().enumerate())
                .all(|(part, pattern)| pattern.matches(value.part(part), frame))
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::{Pattern, RecordPattern};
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

        fn record() -> Value {
            Value::record(Self::SECOND_VARIANT, vec![Value::Bool(true)])
        }
    }

    #[test]
    fn a_record_pattern_takes_its_variant_alone() {
        let mut frame = Frame::new(1);
        let pattern = PatternFixture::holding(Pattern::Copied(0));
        assert!(pattern.matches(PatternFixture::record(), &mut frame));
        assert!(matches!(frame.value(0), Value::Bool(true)));
        let other = Value::record(Value::FIRST_VARIANT, vec![Value::Bool(true)]);
        assert!(!pattern.matches(other, &mut frame));
    }

    #[test]
    fn a_literal_part_decides_the_match() {
        let mut frame = Frame::new(0);
        let taken = PatternFixture::holding(Pattern::Literal(Value::Bool(true)));
        let refused = PatternFixture::holding(Pattern::Literal(Value::Bool(false)));
        assert!(taken.matches(PatternFixture::record(), &mut frame));
        assert!(!refused.matches(PatternFixture::record(), &mut frame));
        assert!(Pattern::Wildcard.matches(Value::Unit, &mut frame));
    }

    #[test]
    fn a_referred_part_writes_the_matched_value() {
        let mut frame = Frame::new(1);
        let cell = PatternFixture::record().into_cell();
        let matched = Value::Reference(Place::of_cell(Rc::clone(&cell)));
        let pattern = PatternFixture::holding(Pattern::Referred(0));
        assert!(pattern.matches(matched, &mut frame));
        Place::of_cell(frame.cell(0)).write(Value::Bool(false));
        assert!(matches!(cell.borrow().part(0), Value::Bool(false)));
    }
}
