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

#[derive(Clone, Copy)]
pub enum KeptValue {
    Temporary,
    BlockLocal,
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

pub struct DeferredTemporary<'n> {
    pub argument: Span,
    pub callee: Option<&'n str>,
}

struct KeptWording {
    dropped: &'static str,
    help: &'static str,
}

struct KeptValueWording {
    noun: &'static str,
    dropped: &'static str,
}

pub struct KeptTemporaryProblems;

impl KeptTemporaryProblems {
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
        let kept_value = Self::kept_value_wording(*kept_value, &wording);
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
        .with_help(wording.help)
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

    fn kept_value_wording(kept: KeptValue, wording: &KeptWording) -> KeptValueWording {
        match kept {
            KeptValue::Temporary => KeptValueWording {
                noun: "a temporary",
                dropped: wording.dropped,
            },
            KeptValue::BlockLocal => KeptValueWording {
                noun: "a local of its argument",
                dropped: "this value is dropped at the end of its block, while the result still borrows it",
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
            },
            KeptUntil::FunctionReturn => KeptWording {
                dropped: "this temporary is dropped when the function returns, while the result still borrows it",
                help: "take the value as a parameter of the function that returns this result, so the caller keeps it alive",
            },
        }
    }
}
