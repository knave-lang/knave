use super::constant_values::ConstantValues;
use super::operand_types::OperandTypes;
use crate::core::{Division, Operand, PrimitiveType};
use crate::types::{Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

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
            Operand::Argument(position) => arguments.get(position).is_some_and(|divisor| {
                self.promotes_argument_division(division.dividend, &divisor.value, arguments)
            }),
            Operand::Constant(value) => {
                self.promotes_constant_division(division.dividend, value, arguments)
            }
            Operand::LargeConstant | Operand::Float => true,
            Operand::Unknown => self.divides_floats(division, arguments, result),
        }
    }

    fn promotes_argument_division(
        &self,
        dividend: Operand,
        divisor: &TypedExpr,
        arguments: &[TypedArgument],
    ) -> bool {
        !self.types.is_integer(&divisor.ty)
            || self.promotes_integer_division(dividend, divisor, arguments)
    }

    fn promotes_constant_division(
        &self,
        dividend: Operand,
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
            Operand::Argument(position) => arguments
                .get(position)
                .is_some_and(|argument| self.types.is_float(&argument.value.ty)),
            Operand::Constant(_) | Operand::LargeConstant => false,
            Operand::Float => true,
            Operand::Unknown => division.spans_the_template && self.types.is_float(result),
        }
    }

    fn promotes_integer_division(
        &self,
        dividend: Operand,
        divisor: &TypedExpr,
        arguments: &[TypedArgument],
    ) -> bool {
        let cannot_divide_by_zero =
            self.is_constant_operand(divisor) && !self.values.has_value(divisor, Self::ZERO);
        let cannot_overflow = !self.values.has_value(divisor, Self::MINUS_ONE)
            || self.is_constant_dividend(dividend, arguments);
        cannot_divide_by_zero && cannot_overflow
    }

    fn is_constant_dividend(&self, dividend: Operand, arguments: &[TypedArgument]) -> bool {
        match dividend {
            Operand::Argument(position) => arguments.get(position).is_some_and(|argument| {
                self.is_constant_operand(&argument.value) && !self.is_type_minimum(&argument.value)
            }),
            Operand::Constant(_) | Operand::LargeConstant => true,
            Operand::Float | Operand::Unknown => false,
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
