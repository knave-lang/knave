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
    pub is_beside_mut_borrow: bool,
    pub copy_bounds: &'n [CopyBound<'n>],
}

pub struct CarriedFields<'n> {
    pub names: &'n [Rc<str>],
    pub owner: &'n str,
    pub span: Span,
    pub hold_mut_borrow: bool,
    pub copy_bounds: &'n [CopyBound<'n>],
}

pub struct UpdatedField<'n> {
    pub name: &'n str,
    pub owner: &'n str,
    pub span: Span,
    pub holds_mut_borrow: bool,
    pub copy_bounds: &'n [CopyBound<'n>],
}

impl DestructorMoveProblems {
    pub fn bound_part(part: &BoundPart<'_>, matched: Span) -> Diagnostic {
        let BoundPart {
            name,
            owner,
            span,
            is_beside_mut_borrow,
            copy_bounds,
        } = part;
        let form = Help::QUOTED_FORM;
        let borrow = if *is_beside_mut_borrow {
            format!(
                "match a `mut` borrow of a name, `(let (value {form}) (match (mut value) ...))`"
            )
        } else {
            format!("match a borrow, `(ref {form})`")
        };
        let diagnostic = Diagnostic::error(
            DiagnosticCode::MOVED_OUT_OF_DESTRUCTOR_TYPE,
            Self::title(&format!("`{name}`"), owner),
            Label::new(*span, format!("this takes `{name}` out of the value")),
        )
        .with_help(Help::quoting(
            format!("{borrow}, which leaves the value whole"),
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
        .with_help(if carried.hold_mut_borrow {
            "bind the old value with `let` and change its fields in place with `set!`, which leaves it whole".to_owned()
        } else {
            format!("set {names} with `assoc` too, for example to a `clone` of the old value")
        });
        Self::with_copy_help(diagnostic, carried.copy_bounds)
    }

    pub fn updated_field(updated: &UpdatedField<'_>) -> Diagnostic {
        let name = format!("`{}{}`", Keyword::MARKER, updated.name);
        let fix = if updated.holds_mut_borrow {
            format!("change `{}` in place with `set!`", Help::QUOTED_FORM)
        } else {
            format!("update a `clone`, `(clone {})`", Help::QUOTED_FORM)
        };
        let diagnostic = Diagnostic::error(
            DiagnosticCode::MOVED_OUT_OF_DESTRUCTOR_TYPE,
            Self::title(&name, updated.owner),
            Label::new(
                updated.span,
                format!("this update takes {name} out of the value"),
            ),
        )
        .with_help(Help::quoting(
            format!("{fix}, which leaves the value whole"),
            updated.span,
        ));
        Self::with_copy_help(diagnostic, updated.copy_bounds)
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
