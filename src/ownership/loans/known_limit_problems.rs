use super::conflict_parts::{ConflictParts, NamedHolder};
use super::lent_place::LentPlace;
use crate::core::BindingArena;
use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::ownership::dropped_value::DroppedValue;
use crate::source::Span;

pub struct KnownLimitProblems;

impl KnownLimitProblems {
    const COPY: &'static str = "keep a value that borrows nothing, with `clone`, or with `(str ...)` for text, in place of this borrow";

    pub fn conflict(parts: &ConflictParts, verb: &str) -> Diagnostic {
        let place = &parts.place;
        Self::limit(&parts.lent_place, parts.lent_span)
            .with_label(Label::new(
                parts.access_span,
                match verb {
                    "end" => format!("`{place}` ends with its block"),
                    "borrow" => format!("`{place}` is borrowed again here"),
                    _ => format!("`{place}` {verb}s here"),
                },
            ))
            .with_note(format!(
                "Knave cannot tell whether {} still holds the borrow there",
                Self::holder(&parts.holder)
            ))
            .with_help(Self::COPY)
    }

    pub fn outlives_the_function(
        lent: LentPlace<'_>,
        dropped: &DroppedValue,
        bindings: &BindingArena,
    ) -> Diagnostic {
        let place = lent.named(bindings);
        Self::limit(&place, lent.span())
            .with_label(Label::new(
                dropped.span(),
                format!("`{place}` ends with the function"),
            ))
            .with_note("the Rust that Knave writes for this call or result needs a borrow that outlives the function")
            .with_help(Self::COPY)
    }

    pub fn untied(parameter: &str, declared: Span, function: &str) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::KNOWN_LIMIT,
            format!("Knave cannot compile the borrow of `{parameter}` in the result of `{function}` yet"),
            Label::new(declared, "the result may borrow from this parameter"),
        )
        .with_note("this is a limit of Knave, and the program can be correct")
        .with_help(format!("return a value that borrows nothing from `{parameter}`, with `clone`, or with `(str ...)` for text"))
    }

    fn limit(place: &str, borrowed: Span) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::KNOWN_LIMIT,
            format!("Knave cannot compile this borrow of `{place}` yet"),
            Label::new(borrowed, format!("this borrows `{place}`")),
        )
        .with_note("this is a limit of Knave, and the program can be correct")
    }

    fn holder(holder: &NamedHolder) -> String {
        match holder {
            NamedHolder::Value(name) => format!("`{name}`"),
            NamedHolder::Call | NamedHolder::Result => "a later value".to_string(),
        }
    }
}
