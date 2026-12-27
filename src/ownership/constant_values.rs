use crate::core::{BindingId, OperatorShape, WideInteger};
use crate::types::constants::{BoundLiteral, CalledOperation, ConstantInteger, IntegerType};
use crate::types::{
    ProgramDefinitions, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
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

    pub fn integer(&self, operand: &TypedExpr) -> ConstantInteger {
        match &operand.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => {
                self.program.ownership.constants.of(*binding)
            }
            _ => self
                .written_integer(operand)
                .map_or(ConstantInteger::Unknown, ConstantInteger::Known),
        }
    }

    pub fn definition_value(&self, binding: BindingId) -> Option<&'p TypedExpr> {
        self.definitions
            .find(binding)
            .map(|definition| &definition.value)
    }

    pub fn integer_type(&self, ty: &Type) -> Option<IntegerType> {
        IntegerType::in_program(self.program, ty)
    }

    fn written_integer(&self, operand: &TypedExpr) -> Option<WideInteger> {
        match &BoundLiteral::or_itself(operand).kind {
            TypedExprKind::Leaf(leaf) => leaf.literal_integer(),
            TypedExprKind::Call(callee, arguments) => {
                self.written_negation(operand, callee, arguments)
            }
            _ => None,
        }
    }

    fn written_negation(
        &self,
        call: &TypedExpr,
        callee: &TypedExpr,
        arguments: &[TypedArgument],
    ) -> Option<WideInteger> {
        let TypedExprKind::Leaf(negated) = &BoundLiteral::or_itself(&arguments.first()?.value).kind
        else {
            return None;
        };
        let value = negated.literal_integer()?;
        match CalledOperation::of(self.program, callee).shape()? {
            OperatorShape::Negation => self.integer_type(&call.ty)?.negate(value).ok(),
            _ => None,
        }
    }
}
