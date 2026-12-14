use super::dropped_value::DroppedValue;
use crate::diagnostic::Label;
use crate::source::Span;

pub struct DroppedValueProblems;

impl DroppedValueProblems {
    pub fn borrow_labels(
        borrowed: Span,
        dropped: &DroppedValue,
        dropped_label: Label,
    ) -> (Label, Option<Label>) {
        if dropped.span() == borrowed {
            return (dropped_label, None);
        }
        let primary = Label::new(
            borrowed,
            format!("this borrows {}", Self::dropped_noun(dropped)),
        );
        (primary, Some(dropped_label))
    }

    pub fn dropped_noun(dropped: &DroppedValue) -> &'static str {
        match dropped {
            DroppedValue::Temporary(_) | DroppedValue::InlinedTemplate(_) => "a temporary value",
            DroppedValue::Local(_)
            | DroppedValue::BlockLocal(_)
            | DroppedValue::FunctionParameter(_)
            | DroppedValue::ClosureParameter(_) => "a local value",
        }
    }

    pub fn dropped_label(dropped: &DroppedValue) -> Label {
        match dropped {
            DroppedValue::Local(defined) => {
                Label::new(*defined, "this local is dropped when the function returns")
            }
            DroppedValue::BlockLocal(defined) => {
                Label::new(*defined, "this local is dropped at the end of its block")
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
}
