use super::lexeme::Lexeme;
use super::operand_values::OperandValues;
use super::operator_operand::OperatorOperand;
use super::operator_positions::OperatorPositions;

pub struct TemplateOperators<'l, 't> {
    lexemes: &'l [Lexeme<'t>],
    positions: OperatorPositions<'l, 't>,
}

impl<'l, 't> TemplateOperators<'l, 't> {
    const SHORT_CIRCUITS: &'static str = "&|";
    const VALUE_ENDS: &'static str = ")]";

    pub(super) fn new(lexemes: &'l [Lexeme<'t>]) -> Self {
        Self {
            lexemes,
            positions: OperatorPositions::new(lexemes),
        }
    }

    pub fn arguments(&self) -> impl Iterator<Item = usize> + '_ {
        self.lexemes.windows(2).filter_map(|pair| match pair {
            [Lexeme::Argument(index), Lexeme::Symbol(symbol)]
            | [Lexeme::Symbol(symbol), Lexeme::Argument(index)]
                if OperatorPositions::OPERATORS.contains(*symbol) =>
            {
                Some(*index)
            }
            _ => None,
        })
    }

    pub fn operands(&self) -> Vec<OperatorOperand> {
        let values = OperandValues::new(self.lexemes);
        self.positions
            .all()
            .flat_map(|operator| values.beside(operator))
            .flatten()
            .collect()
    }

    pub fn short_circuits(&self) -> bool {
        self.lexemes.windows(3).any(|triple| match triple {
            [value, Lexeme::Symbol(first), Lexeme::Symbol(second)] => {
                first == second
                    && Self::SHORT_CIRCUITS.contains(*first)
                    && Self::ends_a_value(value)
            }
            _ => false,
        })
    }

    fn ends_a_value(lexeme: &Lexeme) -> bool {
        match lexeme {
            Lexeme::Symbol(symbol) => Self::VALUE_ENDS.contains(*symbol),
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::core::OperatorOperand;
    use crate::core::ParsedTemplate;

    struct OperatorsFixture;

    impl OperatorsFixture {
        fn parsed(text: &str) -> ParsedTemplate {
            ParsedTemplate::parse(text).expect("a valid template")
        }

        fn operands(text: &str) -> Vec<OperatorOperand> {
            Self::parsed(text).operation().operators().operands()
        }

        fn are_builtin(text: &str) -> bool {
            Self::operands(text)
                .iter()
                .all(|operand| *operand != OperatorOperand::Other)
        }

        fn short_circuits(text: &str) -> bool {
            Self::parsed(text).operation().operators().short_circuits()
        }
    }

    #[test]
    fn names_each_argument_beside_an_operator() {
        assert_eq!(
            OperatorsFixture::operands("{0} == {1}"),
            [OperatorOperand::Argument(0), OperatorOperand::Argument(1)]
        );
        assert_eq!(
            OperatorsFixture::operands("({0}) == -({1})"),
            [OperatorOperand::Argument(0), OperatorOperand::Argument(1)]
        );
    }

    #[test]
    fn finds_values_of_a_builtin_type() {
        for text in [
            "{0} + 1",
            "{0} == b'a'",
            "{0} == true",
            "true != {0}",
            "{0} as i64 == 1",
            "i64::MAX - {0}",
            "{0} == i64::MAX",
            "std::mem::size_of::<i64>() + {0}",
            "cfg!(unix) == {0}",
            "line!() + 1",
            "({0} + 1) * 2",
            "(1 - 1) / {0}",
            "|{!item}| {0}",
            "None::<i64>",
            "Some({0})",
            "{0} + std::mem::size_of::<i64>()",
            "{0} == cfg!(unix)",
            "{0} + ((1))",
            "(({0})) / -1",
        ] {
            assert!(OperatorsFixture::are_builtin(text), "{text}");
        }
    }

    #[test]
    fn finds_values_of_another_type() {
        for text in [
            "option_env!(\"X\") == None",
            "{0} == None",
            "\"a\" == {0}",
            "({0}, 1) == ({1}, 2)",
            "() == {0}",
            "{0}.line != 1",
            "{0}.0 + 1",
            "{0}[1] + 1",
            "f({0}) + 1",
            "{1}({0}) + 1",
            "std::f64::consts::PI * {0}",
            "None::<i64> == {0}",
            "{0} == {1}.len",
            "{0} as (i64) + 1",
            "x + 1",
            "{0} + f({0})",
            "1 + {0}[1]",
            "1 + (f)(2)",
            "::<i64>() + 1",
            "{0}) + 1",
        ] {
            assert!(!OperatorsFixture::are_builtin(text), "{text}");
        }
    }

    #[test]
    fn finds_a_short_circuit() {
        for text in [
            "{0} && {1}",
            "{0} || {1}",
            "f() && true",
            "(1 < 2) || false",
        ] {
            assert!(OperatorsFixture::short_circuits(text), "{text}");
        }
    }

    #[test]
    fn finds_no_short_circuit_in_a_closure_or_a_borrow() {
        for text in [
            "|{!item}| {0}",
            "{0} & {1}",
            "{0} | {1}",
            "&&{0}",
            "(&&{0}, 1)",
        ] {
            assert!(!OperatorsFixture::short_circuits(text), "{text}");
        }
    }
}
