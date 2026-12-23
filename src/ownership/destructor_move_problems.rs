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
    pub written_match: Option<Span>,
    pub borrow: PartBorrow,
    pub copy_bounds: &'n [CopyBound<'n>],
}

#[derive(Clone, Copy)]
pub enum PartBorrow {
    Shared,
    SharedWithClones,
    Mutable,
}

pub struct UpdatedValue<'n> {
    pub taken: &'n [TakenFields<'n>],
    pub span: Span,
    pub fix: &'n UpdateFix,
    pub map: Option<&'n MapField>,
    pub copy_bounds: &'n [CopyBound<'n>],
}

pub struct TakenFields<'n> {
    pub names: Vec<Rc<str>>,
    pub owner: &'n str,
}

impl TakenFields<'_> {
    pub fn add(&mut self, names: &[Rc<str>]) {
        for name in names {
            if !self.names.contains(name) {
                self.names.push(Rc::clone(name));
            }
        }
    }
}

pub struct MapField {
    pub read: String,
    pub constructor: Rc<str>,
}

impl MapField {
    pub const BOUND_VALUE: &'static str = "old";
}

pub enum UpdateFix {
    ChangeValueInPlace,
    ChangeFieldInPlace { read: String },
    CloneField { read: String },
    SetFields { fields: Vec<Rc<str>>, owner: String },
}

impl DestructorMoveProblems {
    pub fn bound_part(part: &BoundPart<'_>) -> Diagnostic {
        let name = format!("`{}`", part.name);
        let diagnostic = Diagnostic::error(
            DiagnosticCode::MOVED_OUT_OF_DESTRUCTOR_TYPE,
            Self::title(&[format!("{name} out of `{}`", part.owner)]),
            Label::new(part.span, format!("this takes {name} out of the value")),
        )
        .with_help(Self::borrow_help(part));
        Self::with_copy_help(diagnostic, part.copy_bounds)
    }

    fn borrow_help(part: &BoundPart<'_>) -> Help {
        let Some(matched) = part.written_match else {
            return Self::borrow_text(part.borrow, "...").into();
        };
        Help::quoting(Self::borrow_text(part.borrow, Help::QUOTED_FORM), matched)
    }

    fn borrow_text(borrow: PartBorrow, matched: &str) -> String {
        let shared = format!("match a borrow, `(ref {matched})`, which leaves the value whole");
        match borrow {
            PartBorrow::Shared => shared,
            PartBorrow::SharedWithClones => {
                format!("{shared}, and `clone` a part that must be owned")
            }
            PartBorrow::Mutable => format!(
                "match a `mut` borrow of a name, `(let (value {matched}) (match (mut value) ...))`, which leaves the value whole"
            ),
        }
    }

    pub fn updated_value(updated: &UpdatedValue<'_>) -> Diagnostic {
        let moves: Vec<String> = (updated.taken.iter())
            .map(|taken| format!("{} out of `{}`", Self::fields(&taken.names), taken.owner))
            .collect();
        let names: Vec<String> = (updated.taken.iter())
            .map(|taken| Self::fields(&taken.names))
            .collect();
        let diagnostic = Diagnostic::error(
            DiagnosticCode::MOVED_OUT_OF_DESTRUCTOR_TYPE,
            Self::title(&moves),
            Label::new(
                updated.span,
                format!("this update takes {} out of the value", names.join(", ")),
            ),
        )
        .with_help(Self::update_help(updated.fix));
        let diagnostic = Self::with_map_help(diagnostic, updated.map);
        Self::with_copy_help(diagnostic, updated.copy_bounds)
    }

    fn update_help(fix: &UpdateFix) -> String {
        match fix {
            UpdateFix::ChangeValueInPlace => {
                "bind the old value with `let` and change its fields in place with `set!`, which leaves it whole".to_owned()
            }
            UpdateFix::ChangeFieldInPlace { read } => {
                format!("change `{read}` in place with `set!`, which leaves the value whole")
            }
            UpdateFix::CloneField { read } => {
                format!("update a `clone`, `(clone {read})`, which leaves the value whole")
            }
            UpdateFix::SetFields { fields, owner } => {
                let clones: Vec<String> = (fields.iter())
                    .map(|field| format!("{0}{field} (clone ({0}{field} {owner}))", Keyword::MARKER))
                    .collect();
                format!(
                    "set {} with `assoc` too, for example `{}`",
                    Self::fields(fields),
                    clones.join(" ")
                )
            }
        }
    }

    fn with_map_help(diagnostic: Diagnostic, map: Option<&MapField>) -> Diagnostic {
        let Some(MapField { read, constructor }) = map else {
            return diagnostic;
        };
        diagnostic.with_help(format!(
            "`set!` changes only a key that the map already has: for a new key, set the field to a new map, as in `(set! {read} ({constructor} ...))`"
        ))
    }

    fn fields(names: &[Rc<str>]) -> String {
        let written: Vec<String> = (names.iter())
            .map(|field| format!("`{}{field}`", Keyword::MARKER))
            .collect();
        written.join(", ")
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

    fn title(moves: &[String]) -> String {
        let owners = match moves {
            [_] => "which has a destructor",
            _ => "which have destructors",
        };
        format!("cannot move {}, {owners}", moves.join(" and "))
    }
}
