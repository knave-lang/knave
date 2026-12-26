use super::ArithmeticFailure;
use super::CalledOperation;
use super::ConstantFailure;
use super::ConstantInteger;
use super::ConstantIntegers;
use super::IntegerType;
use crate::core::{ArithmeticOperation, OperatorShape, WideInteger};
use crate::types::literal_primitives::LiteralPrimitives;
use crate::types::typed::{
    TypedArgument, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedLeaf,
    TypedProgram,
};

pub(super) struct ValueEvaluation<'e> {
    program: &'e TypedProgram,
    settled: &'e ConstantIntegers,
    failures: Vec<ConstantFailure>,
}

impl<'e> ValueEvaluation<'e> {
    pub(super) fn new(program: &'e TypedProgram, settled: &'e ConstantIntegers) -> Self {
        Self {
            program,
            settled,
            failures: Vec::new(),
        }
    }

    pub(super) fn run(mut self, value: &TypedExpr) -> (ConstantInteger, Vec<ConstantFailure>) {
        let integer = self.evaluate(value);
        (integer, self.failures)
    }

    fn evaluate(&mut self, expr: &TypedExpr) -> ConstantInteger {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => self.settled.of(*binding),
            TypedExprKind::Leaf(leaf) => leaf
                .literal_integer()
                .map_or(ConstantInteger::Unknown, ConstantInteger::Known),
            TypedExprKind::Call(callee, arguments) => self.evaluate_call(expr, callee, arguments),
            TypedExprKind::Control(TypedControl::Block(block)) => self.evaluate_block(expr, block),
            _ => self.evaluate_parts(expr),
        }
    }

    fn evaluate_block(&mut self, expr: &TypedExpr, block: &TypedBlock) -> ConstantInteger {
        if let Some(value) = expr.let_block_value() {
            return self.evaluate(value);
        }
        match block.items.as_slice() {
            [TypedBodyItem::Expr(value)] => self.evaluate(value),
            _ => self.evaluate_parts(expr),
        }
    }

    fn evaluate_parts(&mut self, expr: &TypedExpr) -> ConstantInteger {
        let parts: Vec<ConstantInteger> = Self::parts_that_always_run(expr)
            .into_iter()
            .map(|part| self.evaluate(part))
            .collect();
        if parts.contains(&ConstantInteger::Failed) {
            ConstantInteger::Failed
        } else {
            ConstantInteger::Unknown
        }
    }

    fn parts_that_always_run(expr: &TypedExpr) -> Vec<&TypedExpr> {
        match &expr.kind {
            TypedExprKind::Fn(_) | TypedExprKind::Infer(_) => Vec::new(),
            TypedExprKind::Control(TypedControl::If(test, _, _)) => vec![test],
            TypedExprKind::Control(TypedControl::Match(matched)) => vec![&matched.value],
            _ => expr.children(),
        }
    }

    fn evaluate_call(
        &mut self,
        call: &TypedExpr,
        callee: &TypedExpr,
        arguments: &[TypedArgument],
    ) -> ConstantInteger {
        let operation = CalledOperation::of(self.program, callee);
        let operands = self.evaluate_operands(&operation, arguments);
        if operands.contains(&ConstantInteger::Failed) {
            return ConstantInteger::Failed;
        }
        let (Some(shape), Some(ty)) = (operation.shape(), self.integer_type(call)) else {
            return ConstantInteger::Unknown;
        };
        match Self::compute(shape, ty, &operands) {
            Ok(result) => result.map_or(ConstantInteger::Unknown, ConstantInteger::Known),
            Err(cause) => {
                self.failures.push(ConstantFailure {
                    operation: call.span,
                    ty,
                    cause,
                });
                ConstantInteger::Failed
            }
        }
    }

    fn evaluate_operands(
        &mut self,
        operation: &CalledOperation,
        arguments: &[TypedArgument],
    ) -> Vec<ConstantInteger> {
        arguments
            .iter()
            .enumerate()
            .map(|(position, argument)| {
                if operation.always_runs(position) {
                    self.evaluate(&argument.value)
                } else {
                    ConstantInteger::Unknown
                }
            })
            .collect()
    }

    fn integer_type(&self, call: &TypedExpr) -> Option<IntegerType> {
        LiteralPrimitives::new(self.program)
            .primitive(&call.ty)
            .and_then(IntegerType::of)
    }

    fn compute(
        shape: OperatorShape,
        ty: IntegerType,
        operands: &[ConstantInteger],
    ) -> Result<Option<WideInteger>, ArithmeticFailure> {
        let known = |position: usize| match operands.get(position) {
            Some(ConstantInteger::Known(value)) => Some(*value),
            _ => None,
        };
        match shape {
            OperatorShape::Negation => known(0).map(|value| ty.negate(value)).transpose(),
            OperatorShape::Arithmetic(ArithmeticOperation {
                operator,
                left_argument,
                right_argument,
            }) => known(left_argument)
                .zip(known(right_argument))
                .map(|(left, right)| ty.compute(operator, left, right))
                .transpose(),
            OperatorShape::LogicalNot => Ok(None),
        }
    }
}
