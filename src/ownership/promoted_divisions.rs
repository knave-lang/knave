use super::constant_values::ConstantValues;
use super::operand_types::OperandTypes;
use crate::core::{
    NumberLiteral, PrimitiveType, TemplateExpression, TemplateLiteral, UnaryOperator,
};
use crate::types::{Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DivisionOperand {
    Argument(usize),
    Constant(i128),
    LargeConstant,
    Float,
    Unknown,
}

impl DivisionOperand {
    pub fn of(operand: &TemplateExpression) -> Self {
        match operand.unwrapped() {
            TemplateExpression::Placeholder(index) => Self::Argument(*index),
            TemplateExpression::Literal(TemplateLiteral::Number(text)) => {
                Self::number(NumberLiteral::of(text))
            }
            TemplateExpression::Unary(UnaryOperator::Negate, negated) => {
                match negated.unwrapped() {
                    TemplateExpression::Literal(TemplateLiteral::Number(text)) => {
                        Self::number(NumberLiteral::of(text).negated())
                    }
                    _ => Self::Unknown,
                }
            }
            TemplateExpression::Cast(_, Some(target))
                if PrimitiveType::named_in_rust(target).is_some_and(PrimitiveType::is_float) =>
            {
                Self::Float
            }
            _ => Self::Unknown,
        }
    }

    fn number(literal: NumberLiteral) -> Self {
        match literal {
            NumberLiteral::Integer(value) => Self::Constant(value),
            NumberLiteral::Large(_) => Self::LargeConstant,
            NumberLiteral::Float => Self::Float,
            NumberLiteral::Unreadable => Self::Unknown,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Division {
    pub dividend: DivisionOperand,
    pub divisor: DivisionOperand,
    pub spans_the_template: bool,
}

#[derive(Clone, Copy)]
pub(super) struct PromotedDivisions<'p> {
    values: ConstantValues<'p>,
    types: OperandTypes<'p>,
}

impl<'p> PromotedDivisions<'p> {
    const ZERO: i128 = 0;
    const MINUS_ONE: i128 = -1;

    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            values: ConstantValues::new(program),
            types: OperandTypes::new(program),
        }
    }

    pub fn promotes(
        &self,
        division: &Division,
        arguments: &[TypedArgument],
        result: &Type,
    ) -> bool {
        match division.divisor {
            DivisionOperand::Argument(position) => arguments.get(position).is_some_and(|divisor| {
                self.promotes_argument_division(division.dividend, &divisor.value, arguments)
            }),
            DivisionOperand::Constant(value) => {
                self.promotes_constant_division(division.dividend, value, arguments)
            }
            DivisionOperand::LargeConstant | DivisionOperand::Float => true,
            DivisionOperand::Unknown => self.divides_floats(division, arguments, result),
        }
    }

    fn promotes_argument_division(
        &self,
        dividend: DivisionOperand,
        divisor: &TypedExpr,
        arguments: &[TypedArgument],
    ) -> bool {
        !self.types.is_integer(&divisor.ty)
            || self.promotes_integer_division(dividend, divisor, arguments)
    }

    fn promotes_constant_division(
        &self,
        dividend: DivisionOperand,
        divisor: i128,
        arguments: &[TypedArgument],
    ) -> bool {
        match divisor {
            Self::ZERO => false,
            Self::MINUS_ONE => self.is_constant_dividend(dividend, arguments),
            _ => true,
        }
    }

    fn divides_floats(
        &self,
        division: &Division,
        arguments: &[TypedArgument],
        result: &Type,
    ) -> bool {
        match division.dividend {
            DivisionOperand::Argument(position) => arguments
                .get(position)
                .is_some_and(|argument| self.types.is_float(&argument.value.ty)),
            DivisionOperand::Constant(_) | DivisionOperand::LargeConstant => false,
            DivisionOperand::Float => true,
            DivisionOperand::Unknown => division.spans_the_template && self.types.is_float(result),
        }
    }

    fn promotes_integer_division(
        &self,
        dividend: DivisionOperand,
        divisor: &TypedExpr,
        arguments: &[TypedArgument],
    ) -> bool {
        let cannot_divide_by_zero =
            self.is_constant_operand(divisor) && !self.values.has_value(divisor, Self::ZERO);
        let cannot_overflow = !self.values.has_value(divisor, Self::MINUS_ONE)
            || self.is_constant_dividend(dividend, arguments);
        cannot_divide_by_zero && cannot_overflow
    }

    fn is_constant_dividend(&self, dividend: DivisionOperand, arguments: &[TypedArgument]) -> bool {
        match dividend {
            DivisionOperand::Argument(position) => {
                arguments.get(position).is_some_and(|argument| {
                    self.is_constant_operand(&argument.value)
                        && !self.is_type_minimum(&argument.value)
                })
            }
            DivisionOperand::Constant(_) | DivisionOperand::LargeConstant => true,
            DivisionOperand::Float | DivisionOperand::Unknown => false,
        }
    }

    fn is_constant_operand(&self, operand: &TypedExpr) -> bool {
        match &operand.kind {
            TypedExprKind::Leaf(TypedLeaf::Literal(_) | TypedLeaf::Global(_)) => true,
            _ => self.values.negated(operand).is_some_and(Self::is_literal),
        }
    }

    fn is_type_minimum(&self, operand: &TypedExpr) -> bool {
        self.types
            .primitive(&operand.ty)
            .and_then(PrimitiveType::integer_range)
            .is_some_and(|(minimum, _)| {
                minimum < Self::ZERO && self.values.has_value(operand, minimum)
            })
    }

    fn is_literal(operand: &TypedExpr) -> bool {
        matches!(operand.kind, TypedExprKind::Leaf(TypedLeaf::Literal(_)))
    }
}

#[cfg(test)]
mod tests {
    use super::DivisionOperand;
    use crate::core::{ParsedTemplate, TemplateExpression};

    struct OperandFixture;

    impl OperandFixture {
        fn divisor(text: &str) -> DivisionOperand {
            Self::sides(text)[1]
        }

        fn dividend(text: &str) -> DivisionOperand {
            Self::sides(text)[0]
        }

        fn sides(text: &str) -> [DivisionOperand; 2] {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            let operation = template.operation();
            let expression = operation.expression().expect("a supported template");
            match expression.unwrapped() {
                TemplateExpression::Binary(_, dividend, divisor) => {
                    [DivisionOperand::of(dividend), DivisionOperand::of(divisor)]
                }
                other => panic!("{text} is no division: {other:?}"),
            }
        }
    }

    #[test]
    fn reads_a_number_divisor() {
        for (text, value) in [
            ("{0} / 0", DivisionOperand::Constant(0)),
            ("{0} % -1", DivisionOperand::Constant(-1)),
            ("{0} / 1_000_i64", DivisionOperand::Constant(1000)),
            ("{0} / 2.5", DivisionOperand::Float),
            ("{0} / 0.", DivisionOperand::Float),
            ("{0} / 0x0", DivisionOperand::Constant(0)),
            ("{0} / 0b0", DivisionOperand::Constant(0)),
            ("{0} / 0o17_i64", DivisionOperand::Constant(15)),
            ("{0} / (2)", DivisionOperand::Constant(2)),
            ("{0} / ((-1))", DivisionOperand::Constant(-1)),
            ("{0} / -(1)", DivisionOperand::Constant(-1)),
            ("{0} / 2f64", DivisionOperand::Float),
            ("{0} / -2.5", DivisionOperand::Float),
            (
                "{0} / 300000000000000000000000000000000000000",
                DivisionOperand::LargeConstant,
            ),
            (
                "{0} / -170141183460469231731687303715884105728",
                DivisionOperand::Constant(i128::MIN),
            ),
            (
                "{0} / 999999999999999999999999999999999999999999",
                DivisionOperand::Unknown,
            ),
        ] {
            assert_eq!(OperandFixture::divisor(text), value, "{text}");
        }
    }

    #[test]
    fn reads_a_placeholder_and_a_cast_to_a_float() {
        assert_eq!(
            OperandFixture::dividend("({0}) / ({1})"),
            DivisionOperand::Argument(0)
        );
        for text in [
            "{0} as f64 / ({1} as f64)",
            "-{0} as f64 / -{1} as f32",
            "({0} as f64) / ({1} as f64)",
        ] {
            assert_eq!(
                OperandFixture::sides(text),
                [DivisionOperand::Float, DivisionOperand::Float],
                "{text}"
            );
        }
    }

    #[test]
    fn reads_a_computed_operand_as_unknown() {
        for text in [
            "2 * {0} / -1",
            "-{0} / -1",
            "-{0} as i64 / -1",
            "{0}.0 / -1",
            "{0}.abs() / -1",
            "i64::MAX / -1",
            "{0}[0] / -1",
            "*{0} / -1",
            "!{0} / -1",
            "f({0}) / 2",
            "({0} + 1) / 2",
        ] {
            assert_eq!(
                OperandFixture::dividend(text),
                DivisionOperand::Unknown,
                "{text}"
            );
        }
        for text in [
            "{0} / -{1}",
            "{0} / 2.pow(1)",
            "{0} / (1 - 1)",
            "{0} / 2 as i64",
        ] {
            assert_eq!(
                OperandFixture::divisor(text),
                DivisionOperand::Unknown,
                "{text}"
            );
        }
    }
}
