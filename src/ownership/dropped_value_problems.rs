use super::dropped_value::DroppedValue;
use crate::diagnostic::Label;

pub struct DroppedValueProblems;

impl DroppedValueProblems {
    pub fn noun(dropped: &DroppedValue) -> &'static str {
        match dropped {
            DroppedValue::Temporary(_) | DroppedValue::InlinedTemplate(_) => "a temporary value",
            DroppedValue::Local(_)
            | DroppedValue::FunctionParameter(_)
            | DroppedValue::ClosureParameter(_) => "a local value",
        }
    }

    pub fn label(dropped: &DroppedValue) -> Label {
        match dropped {
            DroppedValue::Local(defined) => {
                Label::new(*defined, "this local is dropped when the function returns")
            }
            DroppedValue::Temporary(built) => Label::new(
                *built,
                "this temporary value is dropped when the function returns",
            ),
            DroppedValue::InlinedTemplate(built) => Label::new(
                *built,
                "this `def` is a `rust` template, so this use builds a temporary value that is dropped when the function returns",
            ),
            DroppedValue::FunctionParameter(defined) | DroppedValue::ClosureParameter(defined) => {
                Label::new(
                    *defined,
                    "this parameter owns its value, which is dropped when the function returns",
                )
            }
        }
    }

    pub fn lent_label(dropped: &DroppedValue) -> Label {
        match dropped {
            DroppedValue::Temporary(built) | DroppedValue::InlinedTemplate(built) => Label::new(
                *built,
                "this temporary value is dropped at the end of the statement",
            ),
            DroppedValue::Local(_)
            | DroppedValue::FunctionParameter(_)
            | DroppedValue::ClosureParameter(_) => Self::label(dropped),
        }
    }
}
