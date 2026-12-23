use std::rc::Rc;

use super::moved_value_problems::CopyBound;
use crate::core::Keyword;
use crate::diagnostic::{Diagnostic, DiagnosticCode, Help, Label};
use crate::source::Span;

pub struct DestructorMoveProblems;

pub struct BoundPart<'n> {
    pub name: &'n str,
    pub owner: &'n str,
    pub span: Span,
    pub copy_bounds: &'n [CopyBound<'n>],
}

pub struct CarriedFields<'n> {
    pub names: &'n [Rc<str>],
    pub owner: &'n str,
    pub span: Span,
    pub copy_bounds: &'n [CopyBound<'n>],
}

impl DestructorMoveProblems {
    pub fn bound_part(part: &BoundPart<'_>, matched: Span) -> Diagnostic {
        let BoundPart {
            name,
            owner,
            span,
            copy_bounds,
        } = part;
        let diagnostic = Diagnostic::error(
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
        ));
        Self::with_copy_help(diagnostic, copy_bounds)
    }

    pub fn carried_fields(carried: &CarriedFields<'_>) -> Diagnostic {
        let names: Vec<String> = (carried.names.iter())
            .map(|field| format!("`{}{field}`", Keyword::MARKER))
            .collect();
        let names = names.join(", ");
        let diagnostic = Diagnostic::error(
            DiagnosticCode::MOVED_OUT_OF_DESTRUCTOR_TYPE,
            Self::title(&names, carried.owner),
            Label::new(
                carried.span,
                format!("the new value takes {names} from the old one"),
            ),
        )
        .with_help(format!(
            "set {names} with `assoc` too, for example to a `clone` of the old value"
        ));
        Self::with_copy_help(diagnostic, carried.copy_bounds)
    }

    fn with_copy_help(diagnostic: Diagnostic, bounds: &[CopyBound<'_>]) -> Diagnostic {
        let Some(CopyBound { copy_trait, .. }) = bounds.first() else {
            return diagnostic;
        };
        let written: Vec<String> = (bounds.iter())
            .map(|bound| format!("`({} {})`", bound.parameter, bound.copy_trait))
            .collect();
        diagnostic.with_help(format!(
            "or, if every caller passes a `{copy_trait}` type here, declare {} in the `where` of a `type`",
            written.join(", ")
        ))
    }

    fn title(parts: &str, owner: &str) -> String {
        format!("cannot move {parts} out of `{owner}`, which has a destructor")
    }
}
