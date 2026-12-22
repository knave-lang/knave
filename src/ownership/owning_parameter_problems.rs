use super::owning_parameters::{OwnershipCause, OwningParameter};
use crate::diagnostic::Label;

pub struct OwningParameterProblems;

impl OwningParameterProblems {
    pub fn cause_label(owner: &OwningParameter<'_>) -> Option<Label> {
        Self::owning_use_label(owner).or_else(|| Self::declaration_label(owner))
    }

    pub fn owning_use_label(owner: &OwningParameter<'_>) -> Option<Label> {
        let OwnershipCause::Use(span) = owner.cause else {
            return None;
        };
        let (function, parameter) = (owner.function, owner.parameter);
        Some(Label::at_cause(
            span,
            format!("`{function}` owns `{parameter}` because of this use"),
        ))
    }

    fn declaration_label(owner: &OwningParameter<'_>) -> Option<Label> {
        let OwnershipCause::Declaration(span) = owner.cause else {
            return None;
        };
        let (function, parameter) = (owner.function, owner.parameter);
        Some(Label::at_cause(
            span,
            format!("`{function}` takes `{parameter}` as owned text"),
        ))
    }
}
