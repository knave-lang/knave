use super::borrowed_struct::BorrowedStruct;
use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::source::Span;

pub struct PathProblems;

impl PathProblems {
    pub fn step_after_map_key(step: Span, key: Span) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::STEP_AFTER_MAP_KEY,
            "a map key must be the last step of a path",
            Label::new(step, "this step follows a map key"),
        )
        .with_label(Label::new(key, "this key names a value of a map"))
        .with_help("read the value at the key, change it, and store it at the key")
    }

    pub(in crate::types) fn borrowed_base(borrowed: &BorrowedStruct, base: Span) -> Diagnostic {
        let name = borrowed.name();
        let shown = borrowed.shown();
        let refused = Self::borrowed(name, Label::new(base, format!("this base is a `{shown}`")))
            .with_help(format!(
                "this form moves its base and returns it, so the base must be an owned `{name}`"
            ));
        match borrowed {
            BorrowedStruct::Mutable(_) => {
                refused.with_help(format!("to change the `{shown}` in place, use `set!`"))
            }
            BorrowedStruct::Shared(_) => refused,
        }
    }

    pub fn borrowed_inside(name: &str, step: Span) -> Diagnostic {
        let reached = format!("the path reaches this field through a shared borrow of a `{name}`");
        Self::borrowed(name, Label::new(step, reached)).with_help(format!(
            "a path changes the `{name}` in place, so what holds it, such as a vector, must own it or hold a `(mut {name})`"
        ))
    }

    fn borrowed(name: &str, primary: Label) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::NO_FIELDS,
            format!("cannot change a field of a borrowed `{name}`"),
            primary,
        )
    }
}
