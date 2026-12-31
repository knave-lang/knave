use super::template_lexer::TemplateLexer;
use super::{PrimitiveType, RustPrimitive};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumberLiteral {
    Integer(i128),
    Large(u128),
    Float,
    Unreadable,
}

impl NumberLiteral {
    const RADIX_PREFIXES: [(&'static str, u32); 3] = [("0x", 16), ("0o", 8), ("0b", 2)];
    const DECIMAL_RADIX: u32 = 10;
    const FLOAT_MARKS: [char; 3] = ['.', 'e', 'E'];

    pub fn of(text: &str) -> Self {
        let (prefix, radix) = Self::RADIX_PREFIXES
            .iter()
            .find(|(prefix, _)| text.starts_with(prefix))
            .copied()
            .unwrap_or(("", Self::DECIMAL_RADIX));
        let (digits, suffix) = Self::without_suffix(&text[prefix.len()..], radix);
        let marks_a_float = radix == Self::DECIMAL_RADIX && digits.contains(Self::FLOAT_MARKS);
        if suffix.is_some_and(PrimitiveType::is_float) || marks_a_float {
            return NumberLiteral::Float;
        }
        let digits = TemplateLexer::digits(digits);
        match i128::from_str_radix(&digits, radix) {
            Ok(value) => NumberLiteral::Integer(value),
            Err(_) => u128::from_str_radix(&digits, radix)
                .map_or(NumberLiteral::Unreadable, NumberLiteral::Large),
        }
    }

    pub fn negated(self) -> Self {
        match self {
            NumberLiteral::Integer(value) => NumberLiteral::Integer(-value),
            NumberLiteral::Large(magnitude) if magnitude == i128::MIN.unsigned_abs() => {
                NumberLiteral::Integer(i128::MIN)
            }
            NumberLiteral::Large(_) => NumberLiteral::Unreadable,
            other => other,
        }
    }

    fn without_suffix(text: &str, radix: u32) -> (&str, Option<PrimitiveType>) {
        (1..text.len())
            .filter(|&split| text.is_char_boundary(split))
            .find_map(|split| {
                let suffix = RustPrimitive::named(&text[split..])?;
                let suffixes_the_radix = radix == Self::DECIMAL_RADIX || suffix.is_integer();
                suffixes_the_radix.then_some((&text[..split], Some(suffix)))
            })
            .unwrap_or((text, None))
    }
}

#[cfg(test)]
mod tests {
    use super::NumberLiteral;

    #[test]
    fn reads_an_integer_in_each_radix() {
        for (text, value) in [
            ("12", 12),
            ("1_000", 1000),
            ("0x1f", 31),
            ("0xf32", 3890),
            ("0o17", 15),
            ("0b101", 5),
            ("7i64", 7),
            ("0x1u8", 1),
        ] {
            assert_eq!(
                NumberLiteral::of(text),
                NumberLiteral::Integer(value),
                "{text}"
            );
        }
    }

    #[test]
    fn reads_a_float() {
        for text in ["1.5", "2.", "1e3", "2f64", "1_0.5f32"] {
            assert_eq!(NumberLiteral::of(text), NumberLiteral::Float, "{text}");
        }
    }

    #[test]
    fn reads_an_integer_that_fits_only_u128_as_large() {
        for text in [
            "300000000000000000000000000000000000000",
            "0xffffffffffffffffffffffffffffffffu128",
        ] {
            assert!(
                matches!(NumberLiteral::of(text), NumberLiteral::Large(_)),
                "{text}"
            );
        }
    }

    #[test]
    fn reads_an_integer_too_large_for_u128_as_unreadable() {
        assert_eq!(
            NumberLiteral::of("999999999999999999999999999999999999999999"),
            NumberLiteral::Unreadable
        );
        assert_eq!(
            NumberLiteral::of("300000000000000000000000000000000000000").negated(),
            NumberLiteral::Unreadable
        );
    }

    #[test]
    fn negates_the_magnitude_of_i128_min_into_i128_min() {
        assert_eq!(
            NumberLiteral::of("170141183460469231731687303715884105728").negated(),
            NumberLiteral::Integer(i128::MIN)
        );
    }

    #[test]
    fn negates_only_an_integer() {
        assert_eq!(NumberLiteral::of("3").negated(), NumberLiteral::Integer(-3));
        assert_eq!(NumberLiteral::of("1.5").negated(), NumberLiteral::Float);
    }
}
