use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::source::Span;
use crate::types::Type;

#[derive(Clone, Copy)]
pub enum KeptBorrow {
    OfParameter,
    HeldByParameter,
}

impl KeptBorrow {
    pub fn of(parameter: &Type) -> Self {
        if parameter.is_reference() {
            Self::OfParameter
        } else {
            Self::HeldByParameter
        }
    }
}

pub enum KeptValue {
    Temporary,
    ArgumentLocal,
    LeftBlockLocal,
    MovedPlace(String),
}

#[derive(Clone, Copy)]
pub enum KeptUntil {
    StatementEnd,
    FunctionReturn,
}

pub struct KeptTemporary<'n> {
    pub argument: Span,
    pub callee: &'n str,
    pub parameter: &'n str,
    pub parameter_span: Span,
    pub kept_borrow: KeptBorrow,
    pub kept_until: KeptUntil,
    pub kept_value: KeptValue,
}

struct KeptWording {
    dropped: &'static str,
    help: &'static str,
    left_block_help: &'static str,
}

struct KeptValueWording {
    noun: &'static str,
    dropped: &'static str,
    help: String,
}

pub struct KeptTemporaryProblems;

impl KeptTemporaryProblems {
    const DROPPED_AT_BLOCK_END: &str =
        "this value is dropped at the end of its block, while the result still borrows it";
    const TAKE_AS_PARAMETER: &str = "take the value as a parameter of the function that returns this result, so the caller keeps it alive";

    pub fn kept_temporary(kept: &KeptTemporary<'_>) -> Diagnostic {
        let KeptTemporary {
            argument,
            callee,
            parameter,
            parameter_span,
            kept_borrow,
            kept_until,
            kept_value,
        } = kept;
        let wording = Self::wording(*kept_until);
        let kept_value = Self::kept_value_wording(kept_value, &wording, *kept_until);
        Diagnostic::error(
            DiagnosticCode::KEPT_TEMPORARY_ARGUMENT,
            format!(
                "the result of `{callee}` keeps a borrow of {}",
                kept_value.noun
            ),
            Label::new(*argument, kept_value.dropped),
        )
        .with_label(Label::new(
            *parameter_span,
            Self::kept_borrow_label(*kept_borrow, parameter),
        ))
        .with_help(kept_value.help)
    }

    fn kept_value_wording(
        kept: &KeptValue,
        wording: &KeptWording,
        kept_until: KeptUntil,
    ) -> KeptValueWording {
        match kept {
            KeptValue::Temporary => KeptValueWording {
                noun: "a temporary",
                dropped: wording.dropped,
                help: wording.help.to_string(),
            },
            KeptValue::ArgumentLocal => KeptValueWording {
                noun: "a local of its argument",
                dropped: Self::DROPPED_AT_BLOCK_END,
                help: wording.help.to_string(),
            },
            KeptValue::LeftBlockLocal => KeptValueWording {
                noun: "a local of the block that returns it",
                dropped: Self::DROPPED_AT_BLOCK_END,
                help: wording.left_block_help.to_string(),
            },
            KeptValue::MovedPlace(place) => KeptValueWording {
                noun: "a local that a value moves into",
                dropped: "this value moves into a local that is dropped at the end of its block, while the result still borrows it",
                help: Self::moved_place_help(kept_until, place),
            },
        }
    }

    fn moved_place_help(kept_until: KeptUntil, place: &str) -> String {
        match kept_until {
            KeptUntil::StatementEnd => {
                format!(
                    "pass `{place}` to the call itself instead of a local that takes it, so the result borrows `{place}`"
                )
            }
            KeptUntil::FunctionReturn => Self::TAKE_AS_PARAMETER.to_string(),
        }
    }

    fn kept_borrow_label(kept: KeptBorrow, parameter: &str) -> String {
        match kept {
            KeptBorrow::OfParameter => {
                format!("the returned closure keeps this borrow of `{parameter}`")
            }
            KeptBorrow::HeldByParameter => {
                format!("the returned closure keeps the borrow that `{parameter}` holds")
            }
        }
    }

    fn wording(kept_until: KeptUntil) -> KeptWording {
        match kept_until {
            KeptUntil::StatementEnd => KeptWording {
                dropped: "this temporary is dropped at the end of the statement",
                help: "bind the argument with `let` before the statement that binds the result, so it lives as long as the result",
                left_block_help: "bind the value with `let` before the statement that binds the result, moving into that `let` any `if` or `match` that chooses the value, and make the call after it",
            },
            KeptUntil::FunctionReturn => KeptWording {
                dropped: "this temporary is dropped when the function returns, while the result still borrows it",
                help: Self::TAKE_AS_PARAMETER,
                left_block_help: Self::TAKE_AS_PARAMETER,
            },
        }
    }
}
