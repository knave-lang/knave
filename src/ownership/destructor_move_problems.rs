use std::rc::Rc;

use crate::core::Keyword;
use crate::diagnostic::{Diagnostic, DiagnosticCode, Help, Label};
use crate::source::Span;

pub struct DestructorMoveProblems;

pub struct BoundPart<'n> {
    pub name: &'n str,
    pub owner: &'n str,
    pub span: Span,
}

impl DestructorMoveProblems {
    pub fn bound_part(part: &BoundPart<'_>, matched: Span) -> Diagnostic {
        let BoundPart { name, owner, span } = part;
        Diagnostic::error(
            DiagnosticCode::MOVED_OUT_OF_DESTRUCTOR_TYPE,
            Self::title(&format!("`{name}`"), owner),
            Label::new(*span, format!("this takes `{name}` out of the value")),
        )
        .with_help(Help::quoting(
            format!(
                "match a borrow, `(ref {})`, which leaves the value whole",
                Help::QUOTED_FORM
            ),
            matched,
        ))
    }

    pub fn carried_fields(fields: &[Rc<str>], owner: &str, update: Span) -> Diagnostic {
        let names: Vec<String> = fields
            .iter()
            .map(|field| format!("`{}{field}`", Keyword::MARKER))
            .collect();
        let names = names.join(", ");
        Diagnostic::error(
            DiagnosticCode::MOVED_OUT_OF_DESTRUCTOR_TYPE,
            Self::title(&names, owner),
            Label::new(
                update,
                format!("the new value takes {names} from the old one"),
            ),
        )
        .with_help(format!(
            "set {names} with `assoc` too, for example to a `clone` of the old value"
        ))
    }

    fn title(parts: &str, owner: &str) -> String {
        format!("cannot move {parts} out of `{owner}`, which has a destructor")
    }
}
