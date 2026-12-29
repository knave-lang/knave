use super::borrowed_struct::BorrowedStruct;
use crate::core::ReferenceKind;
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

    pub fn no_collection(shown: &str, key: Span) -> Diagnostic {
        let title = "the path indexes into a value that is no collection";
        Self::refused_key(title, shown, key)
    }

    pub fn borrowed_collection(shown: &str, key: Span) -> Diagnostic {
        let title = "cannot change an element of a borrowed collection";
        Self::refused_key(title, shown, key).with_help(
            "a path changes the collection in place, so what holds it, such as a vector, must own it or hold a `mut` of it",
        )
    }

    fn refused_key(title: &str, shown: &str, key: Span) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::MISMATCHED_TYPES,
            title,
            Label::new(key, format!("this key indexes into {shown}")),
        )
    }

    pub(in crate::types) fn borrowed_base(borrowed: &BorrowedStruct, base: Span) -> Diagnostic {
        let BorrowedStruct {
            name,
            shown,
            access,
            ..
        } = borrowed;
        let refused = Self::borrowed(name, Label::new(base, format!("this base is a `{shown}`")))
            .with_help(format!(
                "this form moves its base and returns it, so the base must be an owned `{name}`"
            ));
        match access {
            ReferenceKind::Mutable => {
                refused.with_help(format!("to change the `{shown}` in place, use `set!`"))
            }
            ReferenceKind::Shared => refused,
        }
    }

    pub(in crate::types) fn borrowed_update_base(
        borrowed: &BorrowedStruct,
        base: Span,
    ) -> Diagnostic {
        Self::borrowed_base(borrowed, base).with_help(format!(
            "bind an owned `{}` first, as in `(let (owned (clone base)) ...)`, and update `owned`",
            borrowed.name
        ))
    }

    pub(in crate::types) fn borrowed_inside(borrowed: &BorrowedStruct, step: Span) -> Diagnostic {
        let BorrowedStruct { name, written, .. } = borrowed;
        let reached = format!("the path reaches this field through a shared borrow of a `{name}`");
        Self::borrowed(name, Label::new(step, reached)).with_help(format!(
            "a path changes the `{name}` in place, so what holds it, such as a vector, must own it or hold a `(mut {written})`"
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
