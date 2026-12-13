use std::borrow::Cow;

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
    FunctionLocal,
    OwnedParameter,
    WrittenOwnedParameter(WrittenParameterUse),
    MovedPlace(String),
}

pub enum WrittenParameterUse {
    Itself(String),
    Changed(String),
    MovedIntoLocal(String),
}

impl WrittenParameterUse {
    fn wording(&self) -> KeptValueWording {
        match self {
            Self::Itself(parameter) => KeptValueWording {
                noun: "a parameter with a written owned type",
                dropped: Self::dropped_with(parameter),
                help: Cow::Owned(format!(
                    "wrap the written type of `{parameter}` in `ref`, so the function borrows the value and the caller keeps it alive"
                )),
            },
            Self::Changed(parameter) => KeptValueWording {
                noun: "a parameter with a written owned type",
                dropped: Self::dropped_with(parameter),
                help: Cow::Owned(format!(
                    "leave out the written type of `{parameter}`, so the function borrows the value to change it and the caller keeps it alive"
                )),
            },
            Self::MovedIntoLocal(parameter) => KeptValueWording {
                noun: "a local that an owned parameter moves into",
                dropped: Cow::Owned(format!(
                    "this value moves out of `{parameter}`, whose written type owns it, so it is dropped when the function returns, while the result still borrows it"
                )),
                help: Cow::Owned(format!(
                    "wrap the written type of `{parameter}` in `ref` and pass `{parameter}` to the call itself instead of a local that takes it, so the caller keeps the value alive"
                )),
            },
        }
    }
}

impl WrittenParameterUse {
    fn dropped_with(parameter: &str) -> Cow<'static, str> {
        Cow::Owned(format!(
            "this value belongs to `{parameter}`, whose written type owns it, so it is dropped when the function returns, while the result still borrows it"
        ))
    }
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
    pub kept_kind: KeptValue,
}

pub struct DeferredTemporary<'n> {
    pub argument: Span,
    pub callee: Option<&'n str>,
}

struct KeptWording {
    dropped: &'static str,
    help: &'static str,
    left_block_help: &'static str,
}

struct KeptValueWording {
    noun: &'static str,
    dropped: Cow<'static, str>,
    help: Cow<'static, str>,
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
            kept_kind,
        } = kept;
        let wording = Self::wording(*kept_until);
        let value_wording = Self::value_wording(kept_kind, &wording);
        Diagnostic::error(
            DiagnosticCode::KEPT_TEMPORARY_ARGUMENT,
            format!(
                "the result of `{callee}` keeps a borrow of {}",
                value_wording.noun
            ),
            Label::new(*argument, value_wording.dropped.into_owned()),
        )
        .with_label(Label::new(
            *parameter_span,
            Self::kept_borrow_label(*kept_borrow, parameter),
        ))
        .with_help(value_wording.help.into_owned())
    }

    pub fn deferred_temporary(deferred: &DeferredTemporary<'_>) -> Diagnostic {
        let (result_owner, runner) = match deferred.callee {
            Some(name) => (format!("`{name}`"), format!("`{name}`")),
            None => ("this template".to_string(), "the template".to_string()),
        };
        Diagnostic::error(
            DiagnosticCode::DEFERRED_TEMPORARY_ARGUMENT,
            format!("the result of {result_owner} borrows a temporary that does not live long enough"),
            Label::new(
                deferred.argument,
                format!(
                    "{runner} runs this argument inside a closure or a loop, which drops its temporary before the result is used"
                ),
            ),
        )
        .with_help(
            "bind the value with `let` before the call and pass its name, so it lives as long as the result; the value is then built once, before the call",
        )
    }

    fn value_wording(kept: &KeptValue, wording: &KeptWording) -> KeptValueWording {
        match kept {
            KeptValue::Temporary => KeptValueWording {
                noun: "a temporary",
                dropped: Cow::Borrowed(wording.dropped),
                help: Cow::Borrowed(wording.help),
            },
            KeptValue::ArgumentLocal => KeptValueWording {
                noun: "a local of its argument",
                dropped: Cow::Borrowed(Self::DROPPED_AT_BLOCK_END),
                help: Cow::Borrowed(wording.help),
            },
            KeptValue::LeftBlockLocal => KeptValueWording {
                noun: "a local of the block that returns it",
                dropped: Cow::Borrowed(Self::DROPPED_AT_BLOCK_END),
                help: Cow::Borrowed(wording.left_block_help),
            },
            KeptValue::FunctionLocal => KeptValueWording {
                noun: "a local value",
                dropped: Cow::Borrowed(
                    "this borrows a local value, which is dropped when the function returns",
                ),
                help: Cow::Borrowed(wording.help),
            },
            KeptValue::OwnedParameter => KeptValueWording {
                noun: "a closure's own parameter",
                dropped: Cow::Borrowed(
                    "this value belongs to the closure's own parameter, which is dropped when the closure returns, while the result still borrows it",
                ),
                help: Cow::Borrowed(
                    "capture the value instead of passing it to the closure, so it outlives the closure's result",
                ),
            },
            KeptValue::WrittenOwnedParameter(parameter_use) => parameter_use.wording(),
            KeptValue::MovedPlace(place) => KeptValueWording {
                noun: "a local that a value moves into",
                dropped: Cow::Borrowed(
                    "this value moves into a local that is dropped at the end of its block, while the result still borrows it",
                ),
                help: Cow::Owned(format!(
                    "pass `{place}` to the call itself instead of a local that takes it, so the result borrows `{place}`"
                )),
            },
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
