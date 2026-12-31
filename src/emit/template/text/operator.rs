use super::rust_text::RustText;
use super::side::Side;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Associativity {
    Left,
    Associative,
    NonAssociative,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::emit) struct RustOperator {
    symbol: &'static str,
    precedence: u8,
    associativity: Associativity,
}

impl RustOperator {
    pub const AND: Self = Self::new("&&", 2, Associativity::Associative);
    pub const OR: Self = Self::new("||", 1, Associativity::Associative);
    const TABLE: [Self; 24] = [
        Self::new("=", 0, Associativity::NonAssociative),
        Self::new("+=", 0, Associativity::NonAssociative),
        Self::new("-=", 0, Associativity::NonAssociative),
        Self::new("*=", 0, Associativity::NonAssociative),
        Self::new("/=", 0, Associativity::NonAssociative),
        Self::new("%=", 0, Associativity::NonAssociative),
        Self::OR,
        Self::AND,
        Self::new("==", 3, Associativity::NonAssociative),
        Self::new("!=", 3, Associativity::NonAssociative),
        Self::new("<", 3, Associativity::NonAssociative),
        Self::new(">", 3, Associativity::NonAssociative),
        Self::new("<=", 3, Associativity::NonAssociative),
        Self::new(">=", 3, Associativity::NonAssociative),
        Self::new("|", 4, Associativity::Left),
        Self::new("^", 5, Associativity::Left),
        Self::new("&", 6, Associativity::Left),
        Self::new("<<", 7, Associativity::Left),
        Self::new(">>", 7, Associativity::Left),
        Self::new("+", 8, Associativity::Left),
        Self::new("-", 8, Associativity::Left),
        Self::new("*", 9, Associativity::Left),
        Self::new("/", 9, Associativity::Left),
        Self::new("%", 9, Associativity::Left),
    ];

    const fn new(symbol: &'static str, precedence: u8, associativity: Associativity) -> Self {
        Self {
            symbol,
            precedence,
            associativity,
        }
    }

    pub fn symbol(self) -> &'static str {
        self.symbol
    }

    pub fn at(token: &str) -> Option<Self> {
        Self::TABLE
            .iter()
            .find(|operator| operator.symbol == token)
            .copied()
    }

    pub fn outermost(text: &str) -> Option<Self> {
        RustText::new(text)
            .tokens()
            .into_iter()
            .filter_map(Self::at)
            .min_by_key(|operator| operator.precedence)
    }

    pub fn needs_parentheses(self, outer: Self, side: Side) -> bool {
        if self.precedence > outer.precedence {
            return false;
        }
        if self.precedence < outer.precedence {
            return true;
        }
        match outer.associativity {
            Associativity::Associative => false,
            Associativity::Left => side == Side::Right,
            Associativity::NonAssociative => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{RustOperator, Side};

    struct OperatorFixture;

    impl OperatorFixture {
        fn at(symbol: &str) -> RustOperator {
            RustOperator::at(symbol).expect("the table holds the operator")
        }
    }

    #[test]
    fn a_comparison_of_a_comparison_needs_parentheses() {
        let equals = OperatorFixture::at("==");
        assert!(equals.needs_parentheses(equals, Side::Left));
        assert!(equals.needs_parentheses(equals, Side::Right));
    }

    #[test]
    fn a_left_associative_operator_needs_parentheses_only_on_the_right() {
        let minus = OperatorFixture::at("-");
        assert!(!minus.needs_parentheses(minus, Side::Left));
        assert!(minus.needs_parentheses(minus, Side::Right));
    }

    #[test]
    fn an_associative_operator_needs_no_parentheses_in_itself() {
        let or = RustOperator::OR;
        assert!(!or.needs_parentheses(or, Side::Right));
    }

    #[test]
    fn an_operator_needs_parentheses_only_in_one_that_binds_more() {
        let (or, and) = (RustOperator::OR, RustOperator::AND);
        assert!(or.needs_parentheses(and, Side::Left));
        assert!(!and.needs_parentheses(or, Side::Right));
    }

    #[test]
    fn the_operator_that_binds_least_is_outermost() {
        let outermost = RustOperator::outermost("a * b + c").map(RustOperator::symbol);
        assert_eq!(outermost, Some("+"));
    }
}
