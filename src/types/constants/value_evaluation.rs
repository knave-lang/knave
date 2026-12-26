use super::ArithmeticFailure;
use super::CalledOperation;
use super::ConstantFailure;
use super::ConstantInteger;
use super::ConstantIntegers;
use super::EarlyExits;
use super::IntegerType;
use crate::core::{ArithmeticOperation, OperatorShape, WideInteger};
use crate::types::literal_primitives::LiteralPrimitives;
use crate::types::typed::{
    TypedArgument, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedLambda,
    TypedLeaf, TypedProgram,
};

pub(super) struct ValueEvaluation<'e> {
    program: &'e TypedProgram,
    settled: &'e ConstantIntegers,
    early_exits: EarlyExits<'e>,
    may_have_exited: bool,
    failures: Vec<ConstantFailure>,
}

impl<'e> ValueEvaluation<'e> {
    pub(super) fn new(program: &'e TypedProgram, settled: &'e ConstantIntegers) -> Self {
        Self {
            program,
            settled,
            early_exits: EarlyExits::new(program),
            may_have_exited: false,
            failures: Vec::new(),
        }
    }

    pub(super) fn run(mut self, value: &TypedExpr) -> (ConstantInteger, Vec<ConstantFailure>) {
        let integer = self.evaluate(value);
        (integer, self.failures)
    }

    fn evaluate(&mut self, expr: &TypedExpr) -> ConstantInteger {
        if self.may_have_exited {
            return ConstantInteger::Unknown;
        }
        match &expr.kind {
            TypedExprKind::Leaf(leaf) => self.evaluate_leaf(expr, leaf),
            TypedExprKind::Call(callee, arguments) => self.evaluate_call(expr, callee, arguments),
            TypedExprKind::Control(control) => self.evaluate_control(expr, control),
            TypedExprKind::Fn(_) | TypedExprKind::Infer(_) => ConstantInteger::Unknown,
            TypedExprKind::Assign(_) | TypedExprKind::Assoc(..) => {
                self.evaluate_in_any_order(expr.children())
            }
            TypedExprKind::Try { value, .. } => {
                let integer = self.evaluate_in_order([value.as_ref()]);
                self.may_have_exited = true;
                integer
            }
            _ => self.evaluate_in_order(expr.children()),
        }
    }

    fn evaluate_leaf(&mut self, expr: &TypedExpr, leaf: &TypedLeaf) -> ConstantInteger {
        self.may_have_exited = self.early_exits.may_happen_in(expr);
        match leaf {
            TypedLeaf::Global(binding, _) => self.settled.of(*binding),
            _ => leaf
                .literal_integer()
                .map_or(ConstantInteger::Unknown, ConstantInteger::Known),
        }
    }

    fn evaluate_in_order<'p>(
        &mut self,
        parts: impl IntoIterator<Item = &'p TypedExpr>,
    ) -> ConstantInteger {
        let mut integer = ConstantInteger::Unknown;
        for part in parts {
            if self.evaluate(part) == ConstantInteger::Failed {
                integer = ConstantInteger::Failed;
            }
        }
        integer
    }

    fn evaluate_in_any_order(&mut self, parts: Vec<&TypedExpr>) -> ConstantInteger {
        let failures_before = self.failures.len();
        let integer = self.evaluate_in_order(parts);
        if self.may_have_exited {
            self.failures.truncate(failures_before);
            return ConstantInteger::Unknown;
        }
        integer
    }

    fn evaluate_control(&mut self, expr: &TypedExpr, control: &TypedControl) -> ConstantInteger {
        match control {
            TypedControl::Block(block) => match Self::held_value(expr, block) {
                Some(value) => self.evaluate(value),
                None => self.evaluate_in_order(block.expressions()),
            },
            TypedControl::If(test, then, otherwise) => {
                let integer = self.evaluate_in_order([test.as_ref()]);
                self.may_have_exited |= self.early_exits.may_happen_in(then)
                    || self.early_exits.may_happen_in(otherwise);
                integer
            }
            TypedControl::Match(matched) => {
                let integer = self.evaluate_in_order([matched.value.as_ref()]);
                self.may_have_exited |= self.early_exits.may_happen_in_an_arm(&matched.arms);
                integer
            }
        }
    }

    fn held_value<'p>(expr: &'p TypedExpr, block: &'p TypedBlock) -> Option<&'p TypedExpr> {
        expr.let_block_value().or_else(|| Self::only_value(block))
    }

    fn only_value(block: &TypedBlock) -> Option<&TypedExpr> {
        match block.items.as_slice() {
            [TypedBodyItem::Expr(value)] => Some(value),
            _ => None,
        }
    }

    fn evaluate_call(
        &mut self,
        call: &TypedExpr,
        callee: &TypedExpr,
        arguments: &[TypedArgument],
    ) -> ConstantInteger {
        match Self::function_literal(callee) {
            Some(lambda) => self.evaluate_literal_call(lambda, arguments),
            None => self.evaluate_operation(call, callee, arguments),
        }
    }

    fn function_literal(callee: &TypedExpr) -> Option<&TypedLambda> {
        match &callee.kind {
            TypedExprKind::Fn(lambda) => Some(lambda),
            TypedExprKind::Control(TypedControl::Block(block)) => {
                Self::held_value(callee, block).and_then(Self::function_literal)
            }
            _ => None,
        }
    }

    fn evaluate_literal_call(
        &mut self,
        lambda: &TypedLambda,
        arguments: &[TypedArgument],
    ) -> ConstantInteger {
        let passed = self.evaluate_in_order(arguments.iter().map(|argument| &argument.value));
        if self.may_have_exited {
            return passed;
        }
        let result = match Self::only_value(&lambda.body) {
            Some(value) => self.evaluate(value),
            None => self.evaluate_in_order(lambda.body.expressions()),
        };
        self.may_have_exited = false;
        match passed {
            ConstantInteger::Failed => ConstantInteger::Failed,
            _ => result,
        }
    }

    fn evaluate_operation(
        &mut self,
        call: &TypedExpr,
        callee: &TypedExpr,
        arguments: &[TypedArgument],
    ) -> ConstantInteger {
        let function = self.evaluate_callee(callee);
        let operation = CalledOperation::of(self.program, callee);
        let operands = self.evaluate_operands(&operation, arguments);
        if function == ConstantInteger::Failed || operands.contains(&Some(ConstantInteger::Failed))
        {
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

    fn evaluate_callee(&mut self, callee: &TypedExpr) -> ConstantInteger {
        match callee.kind {
            TypedExprKind::Leaf(_) => ConstantInteger::Unknown,
            _ => self.evaluate_in_order([callee]),
        }
    }

    fn evaluate_operands(
        &mut self,
        operation: &CalledOperation,
        arguments: &[TypedArgument],
    ) -> Vec<Option<ConstantInteger>> {
        let mut operands = vec![None; arguments.len()];
        for position in operation.running_positions(arguments.len()) {
            if let Some(operand @ None) = operands.get_mut(position) {
                *operand = Some(self.evaluate(&arguments[position].value));
            }
        }
        let skips_an_exit = (arguments.iter().zip(&operands))
            .filter(|(_, operand)| operand.is_none())
            .any(|(argument, _)| self.early_exits.may_happen_in(&argument.value));
        self.may_have_exited |= skips_an_exit || operation.may_exit_early();
        operands
    }

    fn integer_type(&self, call: &TypedExpr) -> Option<IntegerType> {
        LiteralPrimitives::new(self.program)
            .primitive(&call.ty)
            .and_then(IntegerType::of)
    }

    fn compute(
        shape: OperatorShape,
        ty: IntegerType,
        operands: &[Option<ConstantInteger>],
    ) -> Result<Option<WideInteger>, ArithmeticFailure> {
        let known = |position: usize| match operands.get(position) {
            Some(Some(ConstantInteger::Known(value))) => Some(*value),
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
