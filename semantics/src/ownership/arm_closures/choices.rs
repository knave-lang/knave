use super::called_shapes::CalledShapes;
use super::enclosing_function::EnclosingFunction;
use super::parameter_shapes::ParameterShapes;
use super::problems::ArmClosureProblems;
use super::shape_walk::ShapeWalk;
use crate::diagnostic::{DiagnosticCode, Diagnostics};
use crate::ownership::closure_results::ClosureResults;
use crate::ownership::loans::LabeledSpans;
use crate::types::ChildVisit;
use crate::types::{
    DefinitionTable, TypedControl, TypedDefinition, TypedExpr, TypedExprKind, TypedProgram,
};

pub struct ArmClosures<'p> {
    program: &'p TypedProgram,
    reported_captures: LabeledSpans,
}

impl<'p> ArmClosures<'p> {
    pub fn new(program: &'p TypedProgram, diagnostics: &Diagnostics) -> Self {
        Self {
            program,
            reported_captures: LabeledSpans::of_code(
                diagnostics,
                &DiagnosticCode::CAPTURING_FUNCTION_FIELD,
            ),
        }
    }

    pub fn check(&self) -> Diagnostics {
        let choosing = self.definitions_choosing_a_function();
        if choosing.is_empty() {
            return Diagnostics::default();
        }
        let definitions = DefinitionTable::of(self.program);
        let results = ClosureResults::new(self.program, &definitions);
        let parameters = ParameterShapes::new(self.program);
        let problems = ArmClosureProblems::new(&self.program.bindings);
        (choosing.into_iter())
            .flat_map(|definition| {
                let enclosing =
                    EnclosingFunction::new(&definitions, self.program, definition.binding);
                let called = CalledShapes::new(results, &parameters, enclosing);
                ShapeWalk::new(self.program, &parameters, called).conflicts_in(definition)
            })
            .filter(|conflict| !conflict.is_reported_in(&self.reported_captures))
            .map(|conflict| problems.different_functions(&conflict))
            .collect()
    }

    fn definitions_choosing_a_function(&self) -> Vec<&'p TypedDefinition> {
        (self.program.modules.iter())
            .flat_map(|module| &module.definitions)
            .filter(|definition| Self::holds_a_choice_of_a_function(&definition.value))
            .collect()
    }

    fn holds_a_choice_of_a_function(expr: &TypedExpr) -> bool {
        let mut holds = Self::chooses_a_function(expr);
        ChildVisit::of(expr).each(&mut |child| {
            holds = holds || Self::holds_a_choice_of_a_function(child);
        });
        holds
    }

    fn chooses_a_function(expr: &TypedExpr) -> bool {
        matches!(
            expr.kind,
            TypedExprKind::Control(TypedControl::If(..) | TypedControl::Match(_))
        ) && expr.ty.holds_function()
    }
}
