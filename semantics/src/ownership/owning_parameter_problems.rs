use super::ownership_cause::OwnershipCause;
use super::owning_parameter::OwningParameter;
use crate::diagnostic::Label;

pub struct OwningParameterProblems;

impl OwningParameterProblems {
    pub fn need(owner: &OwningParameter<'_>) -> String {
        let (function, parameter) = (owner.function, owner.parameter);
        match owner.cause {
            OwnershipCause::LentUse(_) => {
                format!("`{function}` needs owned text in `{parameter}`")
            }
            _ => format!("`{function}` owns `{parameter}`"),
        }
    }

    pub fn cause_label(owner: &OwningParameter<'_>) -> Label {
        let (function, parameter) = (owner.function, owner.parameter);
        match owner.cause {
            OwnershipCause::Use(span) => Label::at_cause(
                span,
                format!("`{function}` owns `{parameter}` because of this use"),
            ),
            OwnershipCause::LentUse(span) => Label::at_cause(
                span,
                format!("`{function}` needs owned text in `{parameter}` because of this use"),
            ),
            OwnershipCause::NewValue(span) => Label::at_cause(
                span,
                format!("`{function}` owns `{parameter}` because this gives it a new value"),
            ),
            OwnershipCause::Declaration(span) => Label::at_cause(
                span,
                format!("`{function}` takes `{parameter}` as owned text"),
            ),
        }
    }

    pub fn inferred_cause_label(owner: &OwningParameter<'_>) -> Option<Label> {
        let inferred = !matches!(owner.cause, OwnershipCause::Declaration(_));
        inferred.then(|| Self::cause_label(owner))
    }
}
