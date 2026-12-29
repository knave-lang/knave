mod closure_home;

pub use closure_home::ClosureHome;

use super::dropped_value::DroppedValue;
use super::dropped_value_problems::DroppedValueProblems;
use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::source::Span;

pub struct LentParameter<'n> {
    pub span: Span,
    pub closure: &'n str,
}

pub struct LentLocal<'d> {
    pub borrowed: Span,
    pub dropped: &'d DroppedValue,
}

pub struct PassedParameter {
    pub borrowed: Span,
    pub parameter: Span,
}

struct LentSource {
    noun: &'static str,
    primary: Label,
    label: Option<Label>,
}

pub struct LentCall<'n> {
    pub called: &'n str,
    pub aliases: Vec<AliasLabel<'n>>,
    pub home: ClosureHome,
}

pub struct AliasLabel<'n> {
    pub span: Span,
    pub alias: &'n str,
    pub target: &'n str,
}

pub struct LentBorrowProblems;

impl LentBorrowProblems {
    pub fn local(local: LentLocal, lent: LentParameter, call: &LentCall) -> Diagnostic {
        let LentLocal { borrowed, dropped } = local;
        let closure = lent.closure;
        let (primary, label) =
            DroppedValueProblems::borrow(borrowed, dropped, Self::dropped_label(dropped));
        let source = LentSource {
            noun: DroppedValueProblems::noun(dropped),
            primary,
            label,
        };
        let diagnostic = Self::borrow(source, lent, call);
        if dropped.is_block_local() {
            return diagnostic;
        }
        Self::with_defn_help(diagnostic, closure)
    }

    pub fn parameter(passed: PassedParameter, lent: LentParameter, call: &LentCall) -> Diagnostic {
        let closure = lent.closure;
        let source = LentSource {
            noun: "a parameter",
            primary: Label::new(passed.borrowed, "this borrow comes from a parameter"),
            label: Some(Label::new(
                passed.parameter,
                "the borrow this parameter takes can end when the function returns",
            )),
        };
        Self::with_defn_help(Self::borrow(source, lent, call), closure)
    }

    fn borrow(source: LentSource, lent: LentParameter, call: &LentCall) -> Diagnostic {
        let LentParameter { span, closure } = lent;
        let called = call.called;
        let diagnostic = Diagnostic::error(
            DiagnosticCode::LENT_LOCAL_BORROW,
            format!("cannot pass a borrow of {} to `{called}`", source.noun),
            source.primary,
        )
        .with_label(Label::new(
            span,
            format!(
                "`{closure}` ties this parameter to its result, so it needs a borrow that {}",
                call.home.needed_length()
            ),
        ));
        (source.label.into_iter())
            .chain(call.aliases.iter().map(Self::alias_label))
            .fold(diagnostic, Diagnostic::with_label)
    }

    fn with_defn_help(diagnostic: Diagnostic, closure: &str) -> Diagnostic {
        diagnostic.with_help(format!(
            "define `{closure}` with `defn`, where its result can borrow from its argument"
        ))
    }

    fn alias_label(alias: &AliasLabel) -> Label {
        Label::new(
            alias.span,
            format!("`{}` is `{}`", alias.alias, alias.target),
        )
    }

    fn dropped_label(dropped: &DroppedValue) -> Label {
        match dropped {
            DroppedValue::Temporary(built) | DroppedValue::InlinedTemplate(built) => Label::new(
                *built,
                "this temporary value is dropped at the end of the statement",
            ),
            DroppedValue::Local(_)
            | DroppedValue::BlockLocal(_)
            | DroppedValue::FunctionParameter(_)
            | DroppedValue::ClosureParameter(_) => DroppedValueProblems::label(dropped),
        }
    }
}
