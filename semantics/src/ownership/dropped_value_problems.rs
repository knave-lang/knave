use super::dropped_value::DroppedValue;
use crate::diagnostic::Label;
use crate::source::Span;

pub struct DroppedValueProblems;

impl DroppedValueProblems {
    pub fn borrow(
        borrowed: Span,
        dropped: &DroppedValue,
        dropped_label: Label,
    ) -> (Label, Option<Label>) {
        if dropped.span() == borrowed {
            return (dropped_label, None);
        }
        let primary = Label::new(borrowed, format!("this borrows {}", Self::noun(dropped)));
        (primary, Some(dropped_label))
    }

    pub fn noun(dropped: &DroppedValue) -> &'static str {
        match dropped {
            DroppedValue::Temporary(_) | DroppedValue::InlinedTemplate(_) => "a temporary value",
            DroppedValue::Local(_)
            | DroppedValue::BlockLocal(_)
            | DroppedValue::FunctionParameter(_)
            | DroppedValue::ClosureParameter(_)
            | DroppedValue::HeldReference(_) => "a local value",
        }
    }

    pub fn label(dropped: &DroppedValue) -> Label {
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
            DroppedValue::HeldReference(defined) => Label::new(
                *defined,
                "this name holds a borrow, and the name is dropped when the function returns",
            ),
            DroppedValue::FunctionParameter(defined) | DroppedValue::ClosureParameter(defined) => {
                Label::new(
                    *defined,
                    "this parameter owns its value, which is dropped when the function returns",
                )
            }
        }
    }

    pub fn help(dropped: &DroppedValue) -> &'static str {
        match dropped {
            DroppedValue::Local(_) | DroppedValue::BlockLocal(_) => {
                "return an owned value with `(clone ...)`, or borrow from a parameter"
            }
            DroppedValue::Temporary(_) => {
                "return an owned value, or borrow from a parameter or a top-level `def`"
            }
            DroppedValue::InlinedTemplate(_) => "return an owned value, or borrow from a parameter",
            DroppedValue::FunctionParameter(_) => {
                "return an owned value with `(clone ...)`, or give this parameter a borrowed type"
            }
            DroppedValue::HeldReference(_) => {
                "return the borrow that the name holds, or an owned value with `(clone ...)`"
            }
            DroppedValue::ClosureParameter(_) => {
                "return an owned value with `(clone ...)`, or capture the value instead of passing it"
            }
        }
    }
}
