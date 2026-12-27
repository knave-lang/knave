use super::constant_values::ConstantValues;
use super::dropped_value::DroppedValue;
use super::operand_types::OperandTypes;
use super::promoted_definitions::PromotedDefinitions;
use super::promoted_divisions::{Division, DivisionOperand, PromotedDivisions};
use crate::core::{ParsedTemplate, PromotedCalls, TemplateExpression};
use crate::types::constants::BoundLiteral;
use crate::types::{
    ClauseChoice, PassedCall, Type, TypedArgument, TypedControl, TypedExpr, TypedExprKind,
    TypedLeaf, TypedProgram, TypedStructExpr,
};

#[derive(Clone, Copy)]
pub(super) struct PromotedConstants<'p> {
    program: &'p TypedProgram,
    values: ConstantValues<'p>,
    definitions: PromotedDefinitions<'p>,
    divisions: PromotedDivisions<'p>,
    types: OperandTypes<'p>,
}

impl<'p> PromotedConstants<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            values: ConstantValues::new(program),
            definitions: PromotedDefinitions::new(program),
            divisions: PromotedDivisions::new(program),
            types: OperandTypes::new(program),
        }
    }

    pub fn dropped_temporary(&self, borrowed: &TypedExpr) -> Option<DroppedValue> {
        self.dropped_when(borrowed, Self::builds_a_value)
    }

    pub fn dropped_computed_temporary(&self, borrowed: &TypedExpr) -> Option<DroppedValue> {
        self.dropped_when(borrowed, Self::computes_a_value)
    }

    fn dropped_when(
        &self,
        borrowed: &TypedExpr,
        is_temporary: fn(&TypedExpr) -> bool,
    ) -> Option<DroppedValue> {
        let built = if self.definitions.names_an_inlined_template(borrowed) {
            DroppedValue::InlinedTemplate(borrowed.span)
        } else if is_temporary(borrowed) {
            DroppedValue::Temporary(borrowed.span)
        } else {
            return None;
        };
        (!self.is_promoted(borrowed)).then_some(built)
    }

    fn builds_a_value(value: &TypedExpr) -> bool {
        Self::computes_a_value(value)
            || matches!(
                value.kind,
                TypedExprKind::Struct(TypedStructExpr::New(..) | TypedStructExpr::Update(..))
                    | TypedExprKind::Variant(..)
                    | TypedExprKind::Assoc(..)
                    | TypedExprKind::Try { .. }
            )
    }

    fn computes_a_value(value: &TypedExpr) -> bool {
        PassedCall::of(value).is_some() || matches!(value.kind, TypedExprKind::Control(_))
    }

    pub fn is_promoted(&self, value: &TypedExpr) -> bool {
        let value = BoundLiteral::or_itself(value);
        match &value.kind {
            _ if let Some(PassedCall { callee, arguments }) = PassedCall::of(value) => {
                self.promotes_operation(callee, arguments, &value.ty)
            }
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                ParsedTemplate::parse(&template.template)
                    .is_ok_and(|parsed| self.promotes_template(&parsed, &[], &value.ty))
            }
            TypedExprKind::Control(TypedControl::Block(block)) => {
                block.tail().is_none_or(|tail| self.is_promoted(tail))
            }
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => {
                self.values.definition_value(*binding).is_some_and(|value| {
                    self.definitions.emits_without_a_static(value) && self.is_promoted(value)
                })
            }
            TypedExprKind::Leaf(TypedLeaf::Local(_))
            | TypedExprKind::Control(_)
            | TypedExprKind::Struct(TypedStructExpr::Update(..))
            | TypedExprKind::Assoc(..)
            | TypedExprKind::Try { .. } => false,
            _ => value
                .children()
                .into_iter()
                .all(|child| self.is_promoted(child)),
        }
    }

    fn promotes_operation(
        &self,
        callee: &TypedExpr,
        arguments: &[TypedArgument],
        result: &Type,
    ) -> bool {
        arguments
            .iter()
            .all(|argument| self.is_promoted(&argument.value))
            && ClauseChoice::new(self.program).read_selected_template(callee, false, |template| {
                self.promotes_template(template, arguments, result)
            })
    }

    fn promotes_template(
        &self,
        template: &ParsedTemplate,
        arguments: &[TypedArgument],
        result: &Type,
    ) -> bool {
        let operation = template.operation();
        operation.expression().is_ok_and(|whole| {
            let used = TemplateUse {
                arguments,
                result,
                whole,
            };
            self.promotes_node(whole, &used)
        })
    }

    fn promotes_node(&self, node: &TemplateExpression, used: &TemplateUse) -> bool {
        self.allows(node, used)
            && node
                .children()
                .into_iter()
                .all(|child| self.promotes_node(child, used))
    }

    fn allows(&self, node: &TemplateExpression, used: &TemplateUse) -> bool {
        match node {
            TemplateExpression::Reference { mutable, .. } => !mutable,
            TemplateExpression::Unary(..) => self.operates_on_builtins(node, used),
            TemplateExpression::Binary(..) => self.allows_binary(node, used),
            TemplateExpression::Call(..) | TemplateExpression::Macro(..) => {
                PromotedCalls::value(node).is_some()
            }
            other => !Self::is_never_promoted(other),
        }
    }

    fn allows_binary(&self, node: &TemplateExpression, used: &TemplateUse) -> bool {
        let TemplateExpression::Binary(operator, left, right) = node else {
            return true;
        };
        !operator.short_circuits()
            && self.operates_on_builtins(node, used)
            && (!operator.divides() || self.divides_promotably(node, [left, right], used))
    }

    fn is_never_promoted(node: &TemplateExpression) -> bool {
        matches!(
            node,
            TemplateExpression::MethodCall(..)
                | TemplateExpression::Block(_)
                | TemplateExpression::Match(..)
                | TemplateExpression::Closure(_)
                | TemplateExpression::Assignment(..)
        )
    }

    fn operates_on_builtins(&self, node: &TemplateExpression, used: &TemplateUse) -> bool {
        node.operator_operands()
            .into_iter()
            .all(|operand| self.types.is_builtin_operand(operand, used.arguments))
    }

    fn divides_promotably(
        &self,
        node: &TemplateExpression,
        [dividend, divisor]: [&TemplateExpression; 2],
        used: &TemplateUse,
    ) -> bool {
        let division = Division {
            dividend: DivisionOperand::of(dividend),
            divisor: DivisionOperand::of(divisor),
            spans_the_template: std::ptr::eq(node, used.whole.unwrapped()),
        };
        self.divisions
            .promotes(&division, used.arguments, used.result)
    }
}

struct TemplateUse<'u, 't> {
    arguments: &'u [TypedArgument],
    result: &'u Type,
    whole: &'u TemplateExpression<'t>,
}
