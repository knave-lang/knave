use crate::core::{OperatorShape, RunningArguments};
use crate::types::clause_choice::ClauseChoice;
use crate::types::typed::{TypedExpr, TypedProgram};

pub struct CalledOperation {
    template: Option<TemplateFacts>,
}

#[derive(Clone)]
struct TemplateFacts {
    shape: Option<OperatorShape>,
    running: RunningArguments,
    may_exit_early: bool,
}

impl CalledOperation {
    pub fn of(program: &TypedProgram, callee: &TypedExpr) -> Self {
        let template =
            ClauseChoice::new(program).read_selected_template(callee, None, |template| {
                let operation = template.operation();
                Some(TemplateFacts {
                    shape: operation.shape(),
                    running: operation.running_arguments(),
                    may_exit_early: operation.may_exit_early(),
                })
            });
        Self { template }
    }

    pub fn shape(&self) -> Option<OperatorShape> {
        self.template.as_ref()?.shape
    }

    pub(super) fn may_exit_early(&self) -> bool {
        self.template
            .as_ref()
            .is_some_and(|template| template.may_exit_early)
    }

    pub(super) fn running_positions(&self, argument_count: usize) -> Vec<usize> {
        match &self.template {
            Some(template) => template.running.in_order().to_vec(),
            None => (0..argument_count).collect(),
        }
    }
}
