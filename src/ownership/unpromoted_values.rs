use super::constant_values::ConstantValues;
use super::dropped_value::DroppedValue;
use super::promoted_constants::{PromotedConstants, TemplateUse};
use super::promoted_definitions::PromotedDefinitions;
use crate::core::{BindingId, ParsedTemplate, TemplateExpression};
use crate::types::constants::BoundLiteral;
use crate::types::{
    ClauseChoice, PassedCall, Type, TypedArgument, TypedControl, TypedExpr, TypedExprKind,
    TypedLeaf, TypedProgram, TypedStructExpr,
};

#[derive(Clone, Copy)]
pub(super) struct UnpromotedValues<'p> {
    program: &'p TypedProgram,
    constants: PromotedConstants<'p>,
    definitions: PromotedDefinitions<'p>,
    values: ConstantValues<'p>,
}

impl<'p> UnpromotedValues<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            constants: PromotedConstants::new(program),
            definitions: PromotedDefinitions::new(program),
            values: ConstantValues::new(program),
        }
    }

    pub fn dropped_temporary(&self, borrowed: &TypedExpr) -> Option<DroppedValue> {
        let built = if self.definitions.names_an_inlined_template(borrowed) {
            DroppedValue::InlinedTemplate(borrowed.span)
        } else if Self::builds_a_value(borrowed) {
            DroppedValue::Temporary(borrowed.span)
        } else {
            return None;
        };
        self.include(borrowed).then_some(built)
    }

    fn builds_a_value(value: &TypedExpr) -> bool {
        PromotedConstants::computes_a_value(value)
            || matches!(
                value.kind,
                TypedExprKind::Struct(TypedStructExpr::New(..) | TypedStructExpr::Update(..))
                    | TypedExprKind::Variant(..)
                    | TypedExprKind::Assoc(..)
                    | TypedExprKind::Try { .. }
            )
    }

    fn include(&self, value: &TypedExpr) -> bool {
        let value = BoundLiteral::or_itself(value);
        match &value.kind {
            TypedExprKind::Leaf(leaf) => self.include_leaf(leaf, &value.ty),
            TypedExprKind::Call(callee, arguments) => {
                let call = PassedCall { callee, arguments };
                self.include_result(call, &value.ty)
            }
            TypedExprKind::Control(control) => self.include_result_of(control),
            TypedExprKind::Struct(structure) => self.include_struct(structure),
            TypedExprKind::Variant(_, payloads, _) => self.include_any(payloads),
            TypedExprKind::Borrow(_, inner)
            | TypedExprKind::Deref(inner)
            | TypedExprKind::TraitObject(inner, _) => self.include(inner),
            TypedExprKind::Assoc(..) | TypedExprKind::Try { .. } => true,
            TypedExprKind::Fn(_)
            | TypedExprKind::Recur(_)
            | TypedExprKind::Assign(_)
            | TypedExprKind::Infer(_) => false,
        }
    }

    fn include_any<'e>(&self, parts: impl IntoIterator<Item = &'e TypedExpr>) -> bool {
        parts.into_iter().any(|part| self.include(part))
    }

    fn include_leaf(&self, leaf: &TypedLeaf, ty: &Type) -> bool {
        match leaf {
            TypedLeaf::Literal(_) => false,
            TypedLeaf::Local(_) => true,
            TypedLeaf::Global(binding, _) => self.include_definition(*binding),
            TypedLeaf::Rust(template) => ParsedTemplate::parse(&template.template)
                .is_ok_and(|parsed| self.include_template(&parsed, &[], ty)),
        }
    }

    fn include_definition(&self, binding: BindingId) -> bool {
        self.values
            .definition_value(binding)
            .is_some_and(|value| match &value.kind {
                TypedExprKind::Fn(_) => false,
                _ => !self.definitions.emits_without_a_static(value) || self.include(value),
            })
    }

    fn include_result(&self, call: PassedCall<'_>, result: &Type) -> bool {
        ClauseChoice::new(self.program).read_selected_template(
            call.callee,
            Self::runs_a_function(call.callee),
            |template| self.include_template(template, call.arguments, result),
        )
    }

    fn runs_a_function(callee: &TypedExpr) -> bool {
        matches!(
            callee.kind,
            TypedExprKind::Leaf(TypedLeaf::Global(..) | TypedLeaf::Local(_))
                | TypedExprKind::Struct(TypedStructExpr::Field(..))
        )
    }

    fn include_result_of(&self, control: &TypedControl) -> bool {
        self.include_any(control.results())
    }

    fn include_struct(&self, structure: &TypedStructExpr) -> bool {
        match structure {
            TypedStructExpr::New(_, fields) => {
                self.include_any(fields.iter().map(|(_, value)| value))
            }
            TypedStructExpr::Update(..) => true,
            TypedStructExpr::Field(owner, _) => self.include(owner),
        }
    }

    fn include_template(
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
            self.include_node(whole, &used)
        })
    }

    fn include_node(&self, node: &TemplateExpression, used: &TemplateUse) -> bool {
        match node {
            TemplateExpression::Placeholder(position) => (used.arguments.get(*position))
                .is_some_and(|argument| self.include(&argument.value)),
            _ if Self::holds_statements(node) => false,
            _ => {
                !self.constants.allows(node, used)
                    || node
                        .children()
                        .into_iter()
                        .any(|child| self.include_node(child, used))
            }
        }
    }

    fn holds_statements(node: &TemplateExpression) -> bool {
        matches!(
            node,
            TemplateExpression::Block(_)
                | TemplateExpression::Closure(_)
                | TemplateExpression::Assignment(..)
                | TemplateExpression::Let(_)
                | TemplateExpression::If(..)
                | TemplateExpression::Match(..)
        )
    }
}
