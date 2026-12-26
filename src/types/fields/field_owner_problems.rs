use std::rc::Rc;

use super::field_read_site::FieldReadSite;
use crate::core::{BoundField, FieldLabel, Keyword};
use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::source::Span;
use crate::types::problems::TypeProblems;
use crate::types::refusal_wording::RefusalWording;
use crate::types::shown_read_mismatch::ShownReadMismatch;
use crate::types::unifier::LiteralKind;
use crate::types::written_refusal::{UseRefusal, WrittenRefusal};

pub(in crate::types) struct FieldOwnerProblems;

impl FieldOwnerProblems {
    const BOUND_NAMES_IT: &'static str = "this bound names it";
    const NAME_THE_STRUCT: &'static str =
        "name the struct in a signature, as in `(fn ((ref point)) _)`";

    pub(in crate::types) fn ambiguous(field: &str, span: Span) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::CANNOT_INFER,
            "type annotations needed",
            Label::new(
                span,
                format!("cannot tell which struct's `{field}` this is"),
            ),
        )
        .with_help(Self::NAME_THE_STRUCT)
    }

    pub(in crate::types) fn undeclared(label: &FieldLabel, similar: Option<Rc<str>>) -> Diagnostic {
        Self::absent(label, Label::new(label.span, "unknown field"), similar)
    }

    pub(in crate::types) fn read_mismatch(mismatch: &ShownReadMismatch, span: Span) -> Diagnostic {
        let ShownReadMismatch {
            owner,
            field,
            read,
            bound,
        } = mismatch;
        let field = format!("{}{field}", Keyword::MARKER);
        Diagnostic::error(
            DiagnosticCode::MISSING_TRAIT,
            format!(
                "`{owner}` reads `{field}` as `{read}`, but the `has` bound reads it as `{bound}`"
            ),
            Label::new(span, format!("this `{owner}` reads `{field}` as `{read}`")),
        )
        .with_help(format!("pass a struct whose `{field}` reads as `{bound}`"))
    }

    pub(in crate::types) fn unkept(
        refusal: WrittenRefusal,
        field: &str,
        site: &FieldReadSite,
    ) -> Diagnostic {
        let (title, help) = RefusalWording::written().of(refusal, field);
        let unkept = |primary| {
            Diagnostic::error(DiagnosticCode::UNKEPT_FIELD_BOUND, title, primary).with_help(help)
        };
        match refusal {
            WrittenRefusal::Use(UseRefusal::MovesOwner(moved)) => {
                let moves = unkept(Label::new(moved, "value moved here"));
                match site.written_read_label() {
                    Some(read) => moves.with_label(read),
                    None => moves,
                }
            }
            _ => unkept(site.label()),
        }
    }

    pub(in crate::types) fn undeclared_written(
        field: &BoundField,
        similar: Option<Rc<str>>,
    ) -> Diagnostic {
        let label = FieldLabel::from(field);
        Self::absent(
            &label,
            Label::new(field.span, Self::BOUND_NAMES_IT),
            similar,
        )
    }

    fn absent(field: &FieldLabel, primary: Label, similar: Option<Rc<str>>) -> Diagnostic {
        let absent = Diagnostic::error(
            DiagnosticCode::UNKNOWN_FIELD,
            format!("no struct has a field `{}`", field.spelled(&field.name)),
            primary,
        );
        TypeProblems::with_similar_field(absent, field, similar)
    }

    pub(in crate::types) fn unshared_written(field: &BoundField, owner: &str) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::UNSHARED_FIELD_BOUND,
            format!(
                "only `{owner}` has a field `{}{}`",
                Keyword::MARKER,
                field.name
            ),
            Label::new(field.span, Self::BOUND_NAMES_IT),
        )
        .with_help(format!(
            "write `{owner}` in the signature in place of the bound variable"
        ))
    }

    pub(in crate::types) fn literal_owner(literal: LiteralKind, span: Span) -> Diagnostic {
        TypeProblems::no_fields(literal.default_type().names().shown(), span)
    }
}
