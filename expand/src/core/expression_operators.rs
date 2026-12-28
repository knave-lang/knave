use super::lexeme::Lexeme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnaryOperator {
    Negate,
    Not,
    Dereference,
}

impl UnaryOperator {
    pub(super) fn of(lexeme: Lexeme) -> Option<Self> {
        match lexeme {
            Lexeme::Symbol('-') => Some(Self::Negate),
            Lexeme::Symbol('!') => Some(Self::Not),
            Lexeme::Symbol('*') => Some(Self::Dereference),
            _ => None,
        }
    }

    pub fn rust_trait(self) -> &'static str {
        match self {
            Self::Negate => "std::ops::Neg",
            Self::Not => "std::ops::Not",
            Self::Dereference => "std::ops::Deref",
        }
    }
}

pub struct IndexOperator;

impl IndexOperator {
    pub const RUST_TRAIT: &'static str = "std::ops::Index";
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryOperator {
    Multiply,
    Divide,
    Remainder,
    Add,
    Subtract,
    ShiftLeft,
    ShiftRight,
    BitAnd,
    BitXor,
    BitOr,
    Equal,
    NotEqual,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
    And,
    Or,
    Range,
    RangeInclusive,
}

impl BinaryOperator {
    pub const CAST_PRECEDENCE: u8 = 11;
    const LEVELS: [&'static [Self]; 10] = [
        &[Self::Range, Self::RangeInclusive],
        &[Self::Or],
        &[Self::And],
        &[
            Self::Equal,
            Self::NotEqual,
            Self::Less,
            Self::LessOrEqual,
            Self::Greater,
            Self::GreaterOrEqual,
        ],
        &[Self::BitOr],
        &[Self::BitXor],
        &[Self::BitAnd],
        &[Self::ShiftLeft, Self::ShiftRight],
        &[Self::Add, Self::Subtract],
        &[Self::Multiply, Self::Divide, Self::Remainder],
    ];
    const RUST_TRAITS: [(&'static str, &'static [Self]); 12] = [
        ("std::ops::Mul", &[Self::Multiply]),
        ("std::ops::Div", &[Self::Divide]),
        ("std::ops::Rem", &[Self::Remainder]),
        ("std::ops::Add", &[Self::Add]),
        ("std::ops::Sub", &[Self::Subtract]),
        ("std::ops::Shl", &[Self::ShiftLeft]),
        ("std::ops::Shr", &[Self::ShiftRight]),
        ("std::ops::BitAnd", &[Self::BitAnd]),
        ("std::ops::BitXor", &[Self::BitXor]),
        ("std::ops::BitOr", &[Self::BitOr]),
        ("std::cmp::PartialEq", &[Self::Equal, Self::NotEqual]),
        (
            "std::cmp::PartialOrd",
            &[
                Self::Less,
                Self::LessOrEqual,
                Self::Greater,
                Self::GreaterOrEqual,
            ],
        ),
    ];

    pub fn precedence(self) -> u8 {
        Self::LEVELS
            .iter()
            .zip(1_u8..)
            .find_map(|(level, precedence)| level.contains(&self).then_some(precedence))
            .unwrap_or_default()
    }

    pub fn rust_trait(self) -> Option<&'static str> {
        Self::RUST_TRAITS
            .iter()
            .find(|(_, operators)| operators.contains(&self))
            .map(|(rust_trait, _)| *rust_trait)
    }

    pub fn divides(self) -> bool {
        matches!(self, Self::Divide | Self::Remainder)
    }

    pub fn short_circuits(self) -> bool {
        matches!(self, Self::And | Self::Or)
    }

    pub fn compares(self) -> bool {
        matches!(
            self,
            Self::Equal
                | Self::NotEqual
                | Self::Less
                | Self::LessOrEqual
                | Self::Greater
                | Self::GreaterOrEqual
        )
    }

    pub fn makes_a_range(self) -> bool {
        matches!(self, Self::Range | Self::RangeInclusive)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum OperatorToken {
    Binary(BinaryOperator),
    Assignment(Option<BinaryOperator>),
}

impl OperatorToken {
    const SPELLINGS: [(&'static str, Self); 31] = [
        ("<<=", Self::Assignment(Some(BinaryOperator::ShiftLeft))),
        (">>=", Self::Assignment(Some(BinaryOperator::ShiftRight))),
        ("..=", Self::Binary(BinaryOperator::RangeInclusive)),
        ("==", Self::Binary(BinaryOperator::Equal)),
        ("!=", Self::Binary(BinaryOperator::NotEqual)),
        ("<=", Self::Binary(BinaryOperator::LessOrEqual)),
        (">=", Self::Binary(BinaryOperator::GreaterOrEqual)),
        ("&&", Self::Binary(BinaryOperator::And)),
        ("||", Self::Binary(BinaryOperator::Or)),
        ("+=", Self::Assignment(Some(BinaryOperator::Add))),
        ("-=", Self::Assignment(Some(BinaryOperator::Subtract))),
        ("*=", Self::Assignment(Some(BinaryOperator::Multiply))),
        ("/=", Self::Assignment(Some(BinaryOperator::Divide))),
        ("%=", Self::Assignment(Some(BinaryOperator::Remainder))),
        ("^=", Self::Assignment(Some(BinaryOperator::BitXor))),
        ("&=", Self::Assignment(Some(BinaryOperator::BitAnd))),
        ("|=", Self::Assignment(Some(BinaryOperator::BitOr))),
        ("<<", Self::Binary(BinaryOperator::ShiftLeft)),
        (">>", Self::Binary(BinaryOperator::ShiftRight)),
        ("..", Self::Binary(BinaryOperator::Range)),
        ("+", Self::Binary(BinaryOperator::Add)),
        ("-", Self::Binary(BinaryOperator::Subtract)),
        ("*", Self::Binary(BinaryOperator::Multiply)),
        ("/", Self::Binary(BinaryOperator::Divide)),
        ("%", Self::Binary(BinaryOperator::Remainder)),
        ("^", Self::Binary(BinaryOperator::BitXor)),
        ("&", Self::Binary(BinaryOperator::BitAnd)),
        ("|", Self::Binary(BinaryOperator::BitOr)),
        ("<", Self::Binary(BinaryOperator::Less)),
        (">", Self::Binary(BinaryOperator::Greater)),
        ("=", Self::Assignment(None)),
    ];

    const ARM_ARROW: &'static str = "=>";
    const ASSIGNMENT_PRECEDENCE: u8 = 0;

    pub fn read(lexemes: &[Lexeme]) -> Option<(Self, usize)> {
        if Self::spells(lexemes, Self::ARM_ARROW) {
            return None;
        }
        Self::SPELLINGS
            .iter()
            .find(|(spelling, _)| Self::spells(lexemes, spelling))
            .map(|(spelling, token)| (*token, spelling.len()))
    }

    pub fn read_at_the_end<'l, 't>(lexemes: &'l [Lexeme<'t>]) -> Option<(&'l [Lexeme<'t>], Self)> {
        if Self::before_a_spelling(lexemes, Self::ARM_ARROW).is_some() {
            return None;
        }
        Self::SPELLINGS.iter().find_map(|(spelling, token)| {
            Self::before_a_spelling(lexemes, spelling).map(|before| (before, *token))
        })
    }

    pub fn precedence(self) -> u8 {
        match self {
            Self::Assignment(_) => Self::ASSIGNMENT_PRECEDENCE,
            Self::Binary(operator) => operator.precedence(),
        }
    }

    pub fn compares(self) -> bool {
        matches!(self, Self::Binary(operator) if operator.compares())
    }

    fn before_a_spelling<'l, 't>(
        lexemes: &'l [Lexeme<'t>],
        spelling: &str,
    ) -> Option<&'l [Lexeme<'t>]> {
        let (before, end) = lexemes.split_at_checked(lexemes.len().checked_sub(spelling.len())?)?;
        Self::spells(end, spelling).then_some(before)
    }

    fn spells(lexemes: &[Lexeme], spelling: &str) -> bool {
        spelling.len() <= lexemes.len()
            && spelling
                .chars()
                .zip(lexemes)
                .all(|(symbol, lexeme)| *lexeme == Lexeme::Symbol(symbol))
    }
}

#[cfg(test)]
mod tests {
    use super::{BinaryOperator, OperatorToken, UnaryOperator};
    use crate::core::lexeme::Lexeme;
    use crate::core::template_lexer::TemplateLexer;

    struct TokenFixture;

    impl TokenFixture {
        fn read(text: &str) -> Option<(OperatorToken, usize)> {
            OperatorToken::read(&Self::lexed(text))
        }

        fn lexed(text: &str) -> Vec<Lexeme<'_>> {
            TemplateLexer::default().lex(text)
        }

        fn binary_rust_trait(spelling: &str) -> Option<&'static str> {
            match Self::read(spelling) {
                Some((OperatorToken::Binary(operator), _)) => operator.rust_trait(),
                other => panic!("{spelling} is no binary operator: {other:?}"),
            }
        }
    }

    #[test]
    fn reads_the_longest_operator() {
        for (text, token, length) in [
            ("== 1", OperatorToken::Binary(BinaryOperator::Equal), 2),
            ("= 1", OperatorToken::Assignment(None), 1),
            (
                "<<= 1",
                OperatorToken::Assignment(Some(BinaryOperator::ShiftLeft)),
                3,
            ),
            ("< 1", OperatorToken::Binary(BinaryOperator::Less), 1),
            ("&& b", OperatorToken::Binary(BinaryOperator::And), 2),
            (
                "..= 2",
                OperatorToken::Binary(BinaryOperator::RangeInclusive),
                3,
            ),
        ] {
            assert_eq!(TokenFixture::read(text), Some((token, length)), "{text}");
        }
    }

    #[test]
    fn reads_the_longest_operator_at_the_end_and_what_stands_before_it() {
        for (text, before, operator) in [
            ("x == ", "x", "=="),
            ("x = ", "x", "="),
            ("x <<= ", "x", "<<="),
            ("x << ", "x", "<<"),
            ("..=", "", "..="),
            ("x - ", "x", "-"),
        ] {
            assert_eq!(
                OperatorToken::read_at_the_end(&TokenFixture::lexed(text)),
                Some((
                    &TokenFixture::lexed(before)[..],
                    TokenFixture::read(operator).expect("an operator").0
                )),
                "{text}"
            );
        }
    }

    #[test]
    fn reads_no_operator_at_the_end_of_a_value_or_an_arm_arrow() {
        for text in ["", "x", "== x", "x =>"] {
            assert_eq!(
                OperatorToken::read_at_the_end(&TokenFixture::lexed(text)),
                None,
                "{text}"
            );
        }
    }

    #[test]
    fn reads_no_operator_before_a_value() {
        assert_eq!(TokenFixture::read("x"), None);
        assert_eq!(TokenFixture::read("(1)"), None);
    }

    #[test]
    fn ranks_a_product_above_a_sum_and_a_cast_above_both() {
        assert!(BinaryOperator::Multiply.precedence() > BinaryOperator::Add.precedence());
        assert!(BinaryOperator::CAST_PRECEDENCE > BinaryOperator::Divide.precedence());
        assert!(BinaryOperator::Equal.precedence() > BinaryOperator::And.precedence());
        assert!(BinaryOperator::Or.precedence() > BinaryOperator::Range.precedence());
        assert_eq!(BinaryOperator::Range.precedence(), 1);
        assert_eq!(
            BinaryOperator::Remainder.precedence(),
            BinaryOperator::CAST_PRECEDENCE - 1
        );
    }

    #[test]
    fn names_the_rust_trait_of_each_binary_operator() {
        for (spelling, rust_trait) in [
            ("*", Some("std::ops::Mul")),
            ("/", Some("std::ops::Div")),
            ("%", Some("std::ops::Rem")),
            ("+", Some("std::ops::Add")),
            ("-", Some("std::ops::Sub")),
            ("<<", Some("std::ops::Shl")),
            (">>", Some("std::ops::Shr")),
            ("&", Some("std::ops::BitAnd")),
            ("^", Some("std::ops::BitXor")),
            ("|", Some("std::ops::BitOr")),
            ("==", Some("std::cmp::PartialEq")),
            ("!=", Some("std::cmp::PartialEq")),
            ("<", Some("std::cmp::PartialOrd")),
            ("<=", Some("std::cmp::PartialOrd")),
            (">", Some("std::cmp::PartialOrd")),
            (">=", Some("std::cmp::PartialOrd")),
            ("&&", None),
            ("||", None),
            ("..", None),
            ("..=", None),
        ] {
            assert_eq!(
                TokenFixture::binary_rust_trait(spelling),
                rust_trait,
                "{spelling}"
            );
        }
    }

    #[test]
    fn names_the_rust_trait_of_each_unary_operator() {
        for (operator, rust_trait) in [
            (UnaryOperator::Negate, "std::ops::Neg"),
            (UnaryOperator::Not, "std::ops::Not"),
            (UnaryOperator::Dereference, "std::ops::Deref"),
        ] {
            assert_eq!(operator.rust_trait(), rust_trait);
        }
    }
}
