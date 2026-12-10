use std::ops::RangeInclusive;

use crate::core::{Arithmetic, BindingId, Literal, OperatorShape, PrimitiveType};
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

    fn integer_range(&self, ty: &Type) -> Option<RangeInclusive<i128>> {
        let (minimum, maximum) = self.primitive(ty)?.integer_range()?;
        Some(minimum..=maximum)
    }

    fn negated<'e>(&self, operand: &'e TypedExpr) -> Option<&'e TypedExpr> {
        let TypedExprKind::Call(callee, arguments) = &operand.kind else {
            return None;
        };
        let negates =
            ClauseChoice::new(self.program).read_selected_template(callee, false, |template| {
                template.operation().shape() == Some(OperatorShape::Negation)
            });
        arguments
            .first()
            .filter(|_| negates)
            .map(|argument| &argument.value)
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
        Self::literal_integer(operand).or_else(|| {
            self.negated(operand)
                .and_then(Self::literal_integer)
                .and_then(i128::checked_neg)
        })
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
        let range = self.integer_range(&call.ty)?;
        let shape =
            ClauseChoice::new(self.program)
                .read_selected_template(callee, None, |template| template.operation().shape())?;
        self.evaluated_shape(shape, arguments, &range)
    }

    fn evaluated_shape(
        &self,
        shape: OperatorShape,
        arguments: &[TypedArgument],
        range: &RangeInclusive<i128>,
    ) -> Option<i128> {
        match shape {
            OperatorShape::Negation => self
                .evaluated_argument(arguments, 0)?
                .checked_neg()
                .filter(|value| range.contains(value)),
            OperatorShape::Arithmetic(Arithmetic {
                operator,
                left,
                right,
            }) => operator.apply_within(
                self.evaluated_argument(arguments, left)?,
                self.evaluated_argument(arguments, right)?,
                range,
            ),
            OperatorShape::LogicalNot => None,
        }
    }

    fn evaluated_argument(&self, arguments: &[TypedArgument], position: usize) -> Option<i128> {
        self.evaluated(&arguments.get(position)?.value)
    }
}
