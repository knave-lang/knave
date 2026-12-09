use super::constant_values::ConstantValues;
use super::dropped_value::DroppedValue;
use super::local_borrows::LocalBorrows;
use super::operand_types::OperandTypes;
use super::promoted_definitions::PromotedDefinitions;
use super::promoted_divisions::PromotedDivisions;
use crate::core::{OperatorOperand, ParsedTemplate, TemplateOperation, TemplateOperators};
use crate::types::{
    ClauseChoice, PassedCall, Type, TypedArgument, TypedControl, TypedExpr, TypedExprKind,
    TypedLeaf, TypedProgram,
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
        let built = if self.definitions.names_an_inlined_template(borrowed) {
            DroppedValue::InlinedTemplate(borrowed.span)
        } else if PassedCall::of(borrowed).is_some()
            || matches!(borrowed.kind, TypedExprKind::Control(_))
        {
            DroppedValue::Temporary(borrowed.span)
        } else {
            return None;
        };
        (!self.is_promoted(borrowed)).then_some(built)
    }

    pub fn is_promoted(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            _ if let Some(PassedCall { callee, arguments }) = PassedCall::of(value) => {
                self.promotes_operation(callee, arguments, &value.ty)
            }
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                ParsedTemplate::parse(&template.template)
                    .is_ok_and(|parsed| self.promotes_template(&parsed, &[], &value.ty))
            }
            TypedExprKind::Control(TypedControl::Block(block)) => {
                LocalBorrows::tail_of(block).is_none_or(|tail| self.is_promoted(tail))
            }
            TypedExprKind::Leaf(TypedLeaf::Global(binding)) => {
                self.values.definition_value(*binding).is_some_and(|value| {
                    self.definitions.emits_without_a_static(value) && self.is_promoted(value)
                })
            }
            TypedExprKind::Leaf(TypedLeaf::Local(_)) | TypedExprKind::Control(_) => false,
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
        let operators = operation.operators();
        !operation.calls()
            && !operators.short_circuits()
            && self.operates_on_builtins(&operators, arguments)
            && self.divides_by_constants(&operation, arguments, result)
    }

    fn operates_on_builtins(
        &self,
        operators: &TemplateOperators,
        arguments: &[TypedArgument],
    ) -> bool {
        operators.operands().iter().all(|operand| match operand {
            OperatorOperand::Argument(position) => arguments
                .get(*position)
                .is_some_and(|argument| self.types.is_builtin(&argument.value.ty)),
            OperatorOperand::Builtin => true,
            OperatorOperand::Receiver(_) | OperatorOperand::Other => false,
        })
    }

    fn divides_by_constants(
        &self,
        operation: &TemplateOperation,
        arguments: &[TypedArgument],
        result: &Type,
    ) -> bool {
        operation
            .divisions()
            .iter()
            .all(|division| self.divisions.promotes(division, arguments, result))
    }
}
