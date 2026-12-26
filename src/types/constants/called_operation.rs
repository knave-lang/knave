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
}

impl CalledOperation {
    pub fn of(program: &TypedProgram, callee: &TypedExpr) -> Self {
        let template =
            ClauseChoice::new(program).read_selected_template(callee, None, |template| {
                let operation = template.operation();
                Some(TemplateFacts {
                    shape: operation.shape(),
                    running: operation.running_arguments(),
                })
            });
        Self { template }
    }

    pub fn shape(&self) -> Option<OperatorShape> {
        self.template.as_ref()?.shape
    }

    pub(super) fn always_runs(&self, position: usize) -> bool {
        self.template
            .as_ref()
            .is_none_or(|template| template.running.contains(position))
    }
}
