use std::ops::RangeInclusive;

use crate::core::{ArithmeticOperation, BindingId, Literal, OperatorShape, PrimitiveType};
use crate::reader::NumberValue;
use crate::types::{
    ClauseChoice, ProgramDefinitions, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf,
    TypedProgram,
};

#[derive(Clone, Copy)]
pub(super) struct ConstantValues<'p> {
    program: &'p TypedProgram,
    definitions: ProgramDefinitions<'p>,
}

impl<'p> ConstantValues<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            definitions: ProgramDefinitions::new(program),
        }
    }

    pub fn integer(&self, operand: &TypedExpr) -> Option<i128> {
        match &operand.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding)) => self.definition_integer(*binding),
            _ => self.written_integer(operand),
        }
    }

    pub fn definition_value(&self, binding: BindingId) -> Option<&'p TypedExpr> {
        self.definitions
            .find(binding)
            .map(|definition| &definition.value)
    }

    pub fn primitive(&self, ty: &Type) -> Option<PrimitiveType> {
        match ty {
            Type::Primitive(primitive) => Some(*primitive),
            Type::Generic(generic) => self
                .program
                .literal_generics
                .get(generic)
                .map(|literal| literal.default_type()),
            _ => None,
        }
    }

    pub fn integer_range(&self, ty: &Type) -> Option<RangeInclusive<i128>> {
        let (minimum, maximum) = self.primitive(ty)?.integer_range()?;
        Some(minimum..=maximum)
    }

    fn literal_integer(operand: &TypedExpr) -> Option<i128> {
        match &operand.kind {
            TypedExprKind::Leaf(TypedLeaf::Literal(Literal::Number(number))) => {
                match number.value() {
                    NumberValue::Integer(value) => Some(*value),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn written_integer(&self, operand: &TypedExpr) -> Option<i128> {
        match &operand.kind {
            TypedExprKind::Call(callee, arguments) => {
                self.written_negation(operand, callee, arguments)
            }
            _ => Self::literal_integer(operand),
        }
    }

    fn written_negation(
        &self,
        call: &TypedExpr,
        callee: &TypedExpr,
        arguments: &[TypedArgument],
    ) -> Option<i128> {
        let shape = self.shape(callee)?;
        let negates_a_literal = shape == OperatorShape::Negation
            && arguments
                .first()
                .and_then(|argument| Self::literal_integer(&argument.value))
                .is_some();
        negates_a_literal
            .then(|| self.evaluated_shape(call, shape, arguments))
            .flatten()
    }

    fn definition_integer(&self, binding: BindingId) -> Option<i128> {
        self.definition_value(binding)
            .and_then(|value| self.evaluated(value))
    }

    fn evaluated(&self, value: &TypedExpr) -> Option<i128> {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding)) => self.definition_integer(*binding),
            TypedExprKind::Call(callee, arguments) => self.evaluated_call(value, callee, arguments),
            _ => Self::literal_integer(value),
        }
    }

    fn evaluated_call(
        &self,
        call: &TypedExpr,
        callee: &TypedExpr,
        arguments: &[TypedArgument],
    ) -> Option<i128> {
        self.evaluated_shape(call, self.shape(callee)?, arguments)
    }

    fn shape(&self, callee: &TypedExpr) -> Option<OperatorShape> {
        ClauseChoice::new(self.program)
            .read_selected_template(callee, None, |template| template.operation().shape())
    }

    fn evaluated_shape(
        &self,
        call: &TypedExpr,
        shape: OperatorShape,
        arguments: &[TypedArgument],
    ) -> Option<i128> {
        let range = self.integer_range(&call.ty)?;
        match shape {
            OperatorShape::Negation => self
                .evaluated_argument(arguments, 0)?
                .checked_neg()
                .filter(|value| range.contains(value)),
            OperatorShape::Arithmetic(ArithmeticOperation {
                operator,
                left_argument,
                right_argument,
            }) => operator.apply_within(
                self.evaluated_argument(arguments, left_argument)?,
                self.evaluated_argument(arguments, right_argument)?,
                &range,
            ),
            OperatorShape::LogicalNot => None,
        }
    }

    fn evaluated_argument(&self, arguments: &[TypedArgument], position: usize) -> Option<i128> {
        self.evaluated(&arguments.get(position)?.value)
    }
}
