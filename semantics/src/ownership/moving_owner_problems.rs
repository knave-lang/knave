use crate::diagnostic::{Diagnostic, Label};
use crate::types::UseKind;
use crate::types::owners::{MovingOwner, PassingCaller};

pub struct MovingOwnerProblems;

impl MovingOwnerProblems {
    pub fn explained(diagnostic: Diagnostic, owner: Option<&MovingOwner>) -> Diagnostic {
        let Some(owner) = owner else {
            return diagnostic;
        };
        let caused = diagnostic
            .with_label(Self::pass_label(owner))
            .with_note(Self::cause_note(owner));
        (owner.callers.iter())
            .map(|step| Self::caller_note(step, &owner.moving_struct))
            .fold(caused, Diagnostic::with_note)
    }

    fn pass_label(owner: &MovingOwner) -> Label {
        let passed = &owner.moving_struct;
        let message = match owner.passed_by {
            UseKind::Call => format!("this call passes a `{passed}`"),
            UseKind::Value => format!("this function value takes a `{passed}`"),
        };
        Label::new(owner.passed_at, message)
    }

    fn cause_note(owner: &MovingOwner) -> String {
        let MovingOwner {
            parameter,
            function,
            moving_struct,
            ..
        } = owner;
        let cause = format!(
            "`{parameter}` is not Copy because `{function}` is called with `{moving_struct}`"
        );
        if owner.open_parameters.is_empty() {
            return cause;
        }
        let open: Vec<String> = (owner.open_parameters.iter())
            .map(|open| format!("`{open}`"))
            .collect();
        format!(
            "{cause}, which is not Copy for every {}",
            open.join(" and ")
        )
    }

    fn caller_note(step: &PassingCaller, moving_struct: &str) -> String {
        let PassingCaller { caller, callee, .. } = step;
        match &step.parameter {
            Some(parameter) => format!("`{caller}` passes `{parameter}` to `{callee}`"),
            None => format!("`{caller}` calls `{callee}` with the `{moving_struct}`"),
        }
    }
}
