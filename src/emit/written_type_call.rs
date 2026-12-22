use std::rc::Rc;

use super::called_templates::CalledTemplates;
use super::final_turbofish::FinalTurbofish;
use super::fixed_result_call::FixedResultCall;
use super::generic_positions::GenericPositions;
use super::plan::EmitPlan;
use crate::core::{RustTemplate, TypeExpr};
use crate::types::{
    GenericParam, Type, TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

#[derive(Clone, Copy)]
pub struct WrittenTypeCall<'p> {
    program: &'p TypedProgram,
    plan: &'p EmitPlan<'p>,
}

impl<'p> WrittenTypeCall<'p> {
    pub fn new(program: &'p TypedProgram, plan: &'p EmitPlan<'p>) -> Self {
        Self { program, plan }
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
            TypedExprKind::Leaf(TypedLeaf::Global(binding)) => self
                .plan
                .definition(*binding)
                .is_some_and(|definition| self.fixes_its_result(callee, definition)),
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                Self::has_concrete_result(&template.type_expr)
                    && FixedResultCall::is_whole(&template.template)
            }
            _ => false,
        }
    }

    fn has_concrete_result(template_type: &TypeExpr) -> bool {
        GenericPositions::of_template(template_type)
            .is_none_or(|positions| !positions.has_generic_result())
    }

    fn fixes_its_result(&self, callee: &TypedExpr, definition: &TypedDefinition) -> bool {
        let Some(parameters) = Self::result_parameters(definition) else {
            return false;
        };
        match self.emitted_template(callee, definition) {
            Some(template) if parameters.is_empty() => {
                FixedResultCall::is_whole(&template.template)
            }
            Some(template) => Self::final_turbofish_names(&template, &parameters),
            None => parameters.is_empty(),
        }
    }

    fn result_parameters(definition: &TypedDefinition) -> Option<Vec<&GenericParam>> {
        let Type::Function(_, _, result) = &definition.scheme.body else {
            return None;
        };
        let parameters = definition.scheme.params.iter();
        Some(
            parameters
                .filter(|parameter| result.mentions(parameter.id))
                .collect(),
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

    fn final_turbofish_names(template: &RustTemplate, parameters: &[&GenericParam]) -> bool {
        FinalTurbofish::of(&template.template).is_some_and(|turbofish| {
            parameters
                .iter()
                .all(|parameter| turbofish.names(&parameter.name))
        })
    }
}
