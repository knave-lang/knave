use std::rc::Rc;

use super::called_templates::CalledTemplates;
use super::fixed_result_call::FixedResultCall;
use super::owner_rules::OwnerRules;
use super::plan::EmitPlan;
use crate::core::RustTemplate;
use crate::types::{Type, TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

#[derive(Clone, Copy)]
pub struct WrittenTypeCall<'p> {
    program: &'p TypedProgram,
    plan: &'p EmitPlan<'p>,
}

impl<'p> WrittenTypeCall<'p> {
    pub fn new(program: &'p TypedProgram, plan: &'p EmitPlan<'p>) -> Self {
        Self { program, plan }
    }

    pub fn of_rules(rules: &OwnerRules<'p>) -> Self {
        Self::new(rules.program(), rules.plan())
    }

    pub fn emits_alone(&self, block: &TypedExpr) -> bool {
        self.with_fixed_type(block).is_some()
    }

    pub fn with_fixed_type<'e>(&self, block: &'e TypedExpr) -> Option<&'e TypedExpr> {
        block.let_block_value().filter(|value| {
            block.holds_written_type()
                && !Self::is_coerced(value, &block.ty)
                && self.fixes_its_type(value)
        })
    }

    fn is_coerced(value: &TypedExpr, written: &Type) -> bool {
        value.ty.is_reference() && value.ty != *written
    }

    fn fixes_its_type(&self, value: &TypedExpr) -> bool {
        let TypedExprKind::Call(callee, _) = &value.kind else {
            return false;
        };
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => self
                .plan
                .definition(*binding)
                .is_some_and(|definition| self.fixes_its_result(callee, definition)),
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                FixedResultCall::is_whole(&template.template)
            }
            _ => false,
        }
    }

    fn fixes_its_result(&self, callee: &TypedExpr, definition: &TypedDefinition) -> bool {
        self.emitted_template(callee, definition).map_or_else(
            || Self::has_concrete_result(definition),
            |template| FixedResultCall::is_whole(&template.template),
        )
    }

    fn emitted_template(
        &self,
        callee: &TypedExpr,
        definition: &TypedDefinition,
    ) -> Option<Rc<RustTemplate>> {
        let trait_methods = self.program.declarations.traits().methods();
        if trait_methods.get(&definition.binding).is_some() {
            return None;
        }
        CalledTemplates::new(self.program, self.plan).of(callee)
    }

    fn has_concrete_result(definition: &TypedDefinition) -> bool {
        let mut parameters = definition.scheme.params.iter();
        matches!(
            &definition.scheme.body,
            Type::Function(_, _, result) if !parameters.any(|parameter| result.mentions(parameter.id))
        )
    }
}
