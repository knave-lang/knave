use crate::core::{BindingId, OperatorShape};
use crate::types::constants::{CalledOperation, ConstantInteger, IntegerType};
use crate::types::{
    LiteralPrimitives, ProgramDefinitions, Type, TypedArgument, TypedExpr, TypedExprKind,
    TypedLeaf, TypedProgram,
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
        LiteralPrimitives::new(self.program)
            .primitive(ty)
            .and_then(IntegerType::of)
    }

    fn written_integer(&self, operand: &TypedExpr) -> Option<i128> {
        match &operand.kind {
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
    ) -> Option<i128> {
        let TypedExprKind::Leaf(negated) = &arguments.first()?.value.kind else {
            return None;
        };
        let negated = negated.literal_integer()?;
        let shape = CalledOperation::of(self.program, callee).shape()?;
        let range = self.integer_type(&call.ty)?.range();
        (shape == OperatorShape::Negation)
            .then(|| negated.checked_neg())
            .flatten()
            .filter(|value| range.contains(value))
    }
}
