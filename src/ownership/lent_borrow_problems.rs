use super::dropped_value::DroppedValue;
use super::dropped_value_problems::DroppedValueProblems;
use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::source::Span;

pub struct LentParameter<'n> {
    pub span: Span,
    pub closure: &'n str,
}

pub struct LentCall<'n> {
    pub called: &'n str,
    pub aliases: Vec<AliasLabel<'n>>,
}

pub struct AliasLabel<'n> {
    pub span: Span,
    pub alias: &'n str,
    pub target: &'n str,
}

pub struct LentBorrowProblems<'c, 'n> {
    call: &'c LentCall<'n>,
}

impl<'c, 'n> LentBorrowProblems<'c, 'n> {
    pub fn new(call: &'c LentCall<'n>) -> Self {
        Self { call }
    }

    pub fn lent_local_borrow(
        &self,
        borrowed: Span,
        dropped: &DroppedValue,
        lent: LentParameter,
    ) -> Diagnostic {
        let LentParameter { span, closure } = lent;
        let called = self.call.called;
        let (primary, dropped_label) = DroppedValueProblems::borrow_labels(
            borrowed,
            dropped,
            Self::lent_dropped_label(dropped),
        );
        let diagnostic = Diagnostic::error(
            DiagnosticCode::LENT_LOCAL_BORROW,
            format!(
                "cannot pass a borrow of {} to `{called}`",
                DroppedValueProblems::dropped_noun(dropped)
            ),
            primary,
        )
        .with_label(Label::new(
            span,
            format!("`{closure}` ties this parameter to its result, so it needs a borrow that outlives the function"),
        ));
        let diagnostic = dropped_label
            .into_iter()
            .chain(self.call.aliases.iter().map(Self::alias_label))
            .fold(diagnostic, Diagnostic::with_label);
        Self::with_defn_help(diagnostic, dropped, closure)
    }

    fn with_defn_help(diagnostic: Diagnostic, dropped: &DroppedValue, closure: &str) -> Diagnostic {
        match dropped {
            DroppedValue::BlockLocal(_) => diagnostic,
            _ => diagnostic.with_help(format!(
                "define `{closure}` with `defn`, where its result can borrow from its argument"
            )),
        }
    }

    fn alias_label(alias: &AliasLabel) -> Label {
        Label::new(
            alias.span,
            format!("`{}` is `{}`", alias.alias, alias.target),
        )
    }

    fn lent_dropped_label(dropped: &DroppedValue) -> Label {
        match dropped {
            DroppedValue::Temporary(built) | DroppedValue::InlinedTemplate(built) => Label::new(
                *built,
                "this temporary value is dropped at the end of the statement",
            ),
            DroppedValue::Local(_)
            | DroppedValue::BlockLocal(_)
            | DroppedValue::FunctionParameter(_)
            | DroppedValue::ClosureParameter(_) => DroppedValueProblems::dropped_label(dropped),
        }
    }
}
