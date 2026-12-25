use std::rc::Rc;

use super::callee_definitions::{CalleeDefinition, CalleeDefinitions};
use super::plan::EmitPlan;
use super::template_reading::TemplateReading;
use crate::core::{BindingId, RustTemplate};
use crate::types::{ClauseChoice, Type, TypedExpr, TypedProgram};

#[derive(Clone, Copy)]
pub(super) struct CalledTemplates<'p> {
    program: &'p TypedProgram,
    plan: &'p EmitPlan<'p>,
}

impl<'p> CalledTemplates<'p> {
    pub(super) fn new(program: &'p TypedProgram, plan: &'p EmitPlan<'p>) -> Self {
        Self { program, plan }
    }

    pub(super) fn of(&self, callee: &TypedExpr) -> Option<Rc<RustTemplate>> {
        self.with_chosen_clause(CalleeDefinitions::new(self.plan).of(callee), &callee.ty)
    }

    pub(super) fn reading_of(&self, callee: &TypedExpr) -> TemplateReading {
        self.of(callee)
            .map_or(TemplateReading::Unknown, |template| {
                TemplateReading::of(&template.template)
            })
    }

    pub(super) fn of_definition(
        &self,
        binding: BindingId,
        instantiated: &Type,
    ) -> Option<Rc<RustTemplate>> {
        let definition = CalleeDefinitions::new(self.plan).of_definition(binding);
        self.with_chosen_clause(definition, instantiated)
    }

    fn with_chosen_clause(
        &self,
        callee: CalleeDefinition<'_>,
        instantiated: &Type,
    ) -> Option<Rc<RustTemplate>> {
        let CalleeDefinition::Template { template, binding } = callee else {
            return None;
        };
        let definition = binding.and_then(|binding| self.plan.definition(binding));
        Some(definition.map_or_else(
            || Rc::clone(template),
            |definition| {
                ClauseChoice::new(self.program).for_call(template, definition, instantiated)
            },
        ))
    }
}
