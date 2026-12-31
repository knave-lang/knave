use std::rc::Rc;

use super::assigned_place::AssignedPlace;
use super::field_read_use::FieldReadUse;
use super::lent_text::LentText;
use super::lent_text_origin::LentTextOrigin;
use super::owning_parameter::OwningParameter;
use super::owning_parameter_problems::OwningParameterProblems;
use super::place_read::PlaceRead;
use super::problems::OwnershipProblems;
use super::text::refusals::text_holder::TextHolder;
use crate::diagnostic::{Diagnostic, DiagnosticCode, Help, Label};
use crate::source::Span;
use crate::types::SuggestedType;

pub struct MacroFieldRead<'n> {
    pub macro_name: Rc<str>,
    pub field: Rc<str>,
    pub field_span: Span,
    pub field_type: SuggestedType,
    pub used: FieldReadUse<'n>,
}

pub struct NeedsOwnershipProblems;

impl NeedsOwnershipProblems {
    const DISTINCT_PARAMETER_SUFFIX: &'static str = "-value";
    const BORROWED_ARGUMENT_TITLE: &'static str =
        "this value is borrowed, but the call needs to own it";

    pub fn needs_ownership(span: Span) -> Diagnostic {
        Self::borrowed_argument(span).with_help("pass a copy with `(clone ...)`")
    }

    pub fn needs_owned_text(text: &LentText<'_>) -> Diagnostic {
        let diagnostic = Diagnostic::error(
            DiagnosticCode::NEEDS_OWNERSHIP,
            Self::lent_text_title(text),
            Label::new(text.span, "this needs owned text"),
        );
        Self::with_owner(diagnostic, text.owner.as_ref())
            .with_help(Self::owned_text_help(&text.origin, text.span))
    }

    pub fn with_owner(diagnostic: Diagnostic, owner: Option<&OwningParameter<'_>>) -> Diagnostic {
        (owner.map(OwningParameterProblems::cause_label).into_iter())
            .fold(diagnostic, Diagnostic::with_label)
    }

    pub fn owned_text_help(origin: &LentTextOrigin<'_>, span: Span) -> Help {
        match origin {
            LentTextOrigin::User(_) | LentTextOrigin::Call => Help::quoting(
                format!("make owned text with `(str {})`", Help::QUOTED_FORM),
                span,
            ),
            LentTextOrigin::Inside(holder) => Self::each_owned_help(*holder, span),
            LentTextOrigin::BehindAReference => {
                Help::new("give a reference to owned text, as `(ref name)` does".to_string())
            }
            LentTextOrigin::Macro => Help::new("make owned text with `(str ...)`".to_string()),
        }
    }

    fn each_owned_help(holder: TextHolder, span: Span) -> Help {
        let held = Help::QUOTED_FORM;
        let owning = match holder {
            TextHolder::Vector => format!("(collect (map (iter {held}) str))"),
            TextHolder::Iterator => format!("(map {held} str)"),
            TextHolder::Option => format!("(map-some {held} str)"),
            TextHolder::Other => {
                return Help::new("make each text inside it owned with `(str ...)`".to_string());
            }
        };
        Help::quoting(format!("make each text owned, as `{owning}` does"), span)
    }

    fn lent_text_title(text: &LentText<'_>) -> String {
        let lent = match &text.origin {
            LentTextOrigin::User(Some(PlaceRead {
                written,
                field_owner: Some(owner),
            })) => format!("`{written}` is a reference to `{owner}`'s text"),
            LentTextOrigin::User(Some(PlaceRead { written, .. })) => {
                format!("`{written}` is a reference to text")
            }
            LentTextOrigin::User(None)
            | LentTextOrigin::Call
            | LentTextOrigin::Macro
            | LentTextOrigin::Inside(_)
            | LentTextOrigin::BehindAReference => "this value is a reference to text".to_string(),
        };
        match &text.owner {
            Some(owner) => format!(
                "{lent}, but `{}` owns `{}`",
                owner.function, owner.parameter
            ),
            None => format!("{lent}, but this use needs owned text"),
        }
    }

    pub fn macro_field_needs_ownership(read: &MacroFieldRead<'_>) -> Diagnostic {
        let MacroFieldRead {
            macro_name, field, ..
        } = read;
        let shown = format!("(ref {})", read.field_type.shown);
        let written = format!("(ref {})", read.field_type.written);
        Diagnostic::error(
            DiagnosticCode::NEEDS_OWNERSHIP,
            Self::BORROWED_ARGUMENT_TITLE,
            Label::new(
                read.field_span,
                format!("`{macro_name}` passes this field as a borrow"),
            ),
        )
        .with_help(format!(
            "`{macro_name}` passes `:{field}` as a `{shown}`; {}",
            Self::borrowed_field_fix(read, &written)
        ))
    }

    fn borrowed_field_fix(read: &MacroFieldRead<'_>, borrowed: &str) -> String {
        let field = &read.field;
        match &read.used {
            FieldReadUse::Call(callee) => format!(
                "take a borrow and clone it, as in `(fn (({field} {borrowed})) ({callee} (clone {field})))`"
            ),
            FieldReadUse::Assignment(place) => {
                let parameter = Self::parameter_beside(field, place);
                let written = &place.written;
                format!(
                    "take a borrow and clone it, as in `(fn (({parameter} {borrowed})) (set! {written} (clone {parameter})))`"
                )
            }
            FieldReadUse::UnwrittenAssignment => {
                format!("annotate the parameter as `{borrowed}` and clone it before you assign it")
            }
            FieldReadUse::Unnamed => format!(
                "annotate the parameter as `{borrowed}` and clone it before the owning call"
            ),
        }
    }

    fn parameter_beside(field: &str, place: &AssignedPlace<'_>) -> String {
        if place.locals.contains(&field) {
            format!("{field}{}", Self::DISTINCT_PARAMETER_SUFFIX)
        } else {
            field.to_string()
        }
    }

    pub fn needs_pipeline_ownership(span: Span) -> Diagnostic {
        OwnershipProblems::pipeline_wording(Self::borrowed_argument(span), "this value", "...")
    }

    fn borrowed_argument(span: Span) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::NEEDS_OWNERSHIP,
            Self::BORROWED_ARGUMENT_TITLE,
            Label::new(span, "only a borrow is available here"),
        )
    }
}
