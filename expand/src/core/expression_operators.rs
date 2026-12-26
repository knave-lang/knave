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

    pub fn precedence(self) -> u8 {
        Self::LEVELS
            .iter()
            .zip(1_u8..)
            .find_map(|(level, precedence)| level.contains(&self).then_some(precedence))
            .unwrap_or_default()
    }

    pub fn divides(self) -> bool {
        matches!(self, Self::Divide | Self::Remainder)
    }

    pub fn short_circuits(self) -> bool {
        matches!(self, Self::And | Self::Or)
    }

    pub fn gives_a_boolean(self) -> bool {
        matches!(
            self,
            Self::Equal
                | Self::NotEqual
                | Self::Less
                | Self::LessOrEqual
                | Self::Greater
                | Self::GreaterOrEqual
                | Self::And
                | Self::Or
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

    pub fn read(lexemes: &[Lexeme]) -> Option<(Self, usize)> {
        if Self::spells(lexemes, Self::ARM_ARROW) {
            return None;
        }
        Self::SPELLINGS
            .iter()
            .find(|(spelling, _)| Self::spells(lexemes, spelling))
            .map(|(spelling, token)| (*token, spelling.len()))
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
    use super::{BinaryOperator, OperatorToken};
    use crate::core::template_lexer::TemplateLexer;

    struct TokenFixture;

    impl TokenFixture {
        fn read(text: &str) -> Option<(OperatorToken, usize)> {
            OperatorToken::read(&TemplateLexer::default().lex(text))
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
    fn a_comparison_and_a_logical_operator_give_a_boolean() {
        for operator in [
            BinaryOperator::Equal,
            BinaryOperator::NotEqual,
            BinaryOperator::Less,
            BinaryOperator::LessOrEqual,
            BinaryOperator::Greater,
            BinaryOperator::GreaterOrEqual,
            BinaryOperator::And,
            BinaryOperator::Or,
        ] {
            assert!(operator.gives_a_boolean(), "{operator:?}");
        }
        for operator in [
            BinaryOperator::Add,
            BinaryOperator::ShiftLeft,
            BinaryOperator::Range,
        ] {
            assert!(!operator.gives_a_boolean(), "{operator:?}");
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
}
