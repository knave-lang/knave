use super::conflict_parts::{ConflictParts, NamedHolder};
use super::conflict_wording::ConflictWording;
use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};

pub struct LoanConflictProblems {
    parts: ConflictParts,
}

impl ConflictWording for LoanConflictProblems {
    fn changed_while_lent(&self) -> Diagnostic {
        let (place, holder) = (&self.parts.place, self.holder());
        self.labeled(
            Diagnostic::error(
                DiagnosticCode::CONFLICTS_WITH_LOAN,
                format!("`{place}` changes while {holder} still borrows it"),
                Label::new(self.parts.access_span, format!("`{place}` changes here")),
            ),
            "the change",
        )
        .with_help(self.help("changing"))
    }

    fn moved_while_lent(&self) -> Diagnostic {
        let (place, holder) = (&self.parts.place, self.holder());
        self.labeled(
            Diagnostic::error(
                DiagnosticCode::MOVED_WHILE_LENT,
                format!("`{place}` moves while {holder} still borrows it"),
                Label::new(self.parts.access_span, format!("`{place}` moves here")),
            ),
            "the move",
        )
        .with_help(self.help("moving"))
    }

    fn borrowed_while_lent_as_mut(&self) -> Diagnostic {
        self.used_while_lent_as_mut("borrowed", "this borrow")
            .with_help(self.finishing_help("borrowing"))
    }

    fn copied_while_lent_as_mut(&self) -> Diagnostic {
        self.used_while_lent_as_mut("read", "this read")
            .with_help(self.finishing_help("reading"))
    }
}

impl LoanConflictProblems {
    pub fn new(parts: ConflictParts) -> Self {
        Self { parts }
    }

    fn used_while_lent_as_mut(&self, used: &str, conflicting: &str) -> Diagnostic {
        let (place, holder) = (&self.parts.place, self.holder());
        self.labeled(
            Diagnostic::error(
                DiagnosticCode::CONFLICTS_WITH_LOAN,
                format!("`{place}` is {used} while {holder} still borrows it as `mut`"),
                Label::new(self.parts.access_span, format!("`{place}` is {used} here")),
            ),
            conflicting,
        )
    }

    fn help(&self, acting: &str) -> String {
        let finishing = self.finishing_help(acting);
        match &self.parts.holder {
            NamedHolder::Value(_) | NamedHolder::EarlierPass(_) => format!(
                "{finishing}, or copy what you need out of `{}` first",
                self.parts.lent_place
            ),
            NamedHolder::Call | NamedHolder::ChangingCall | NamedHolder::Result => finishing,
        }
    }

    fn finishing_help(&self, acting: &str) -> String {
        let (place, lent) = (&self.parts.place, &self.parts.lent_place);
        match &self.parts.holder {
            NamedHolder::Value(_) | NamedHolder::EarlierPass(_) => {
                format!("finish using {} before {acting} `{place}`", self.holder())
            }
            NamedHolder::Call => {
                format!("bind a `clone` of `{lent}` to a local before the call, and pass the local")
            }
            NamedHolder::ChangingCall => format!(
                "bind the argument that uses `{place}` to a local before the call, and pass the local"
            ),
            NamedHolder::Result => format!(
                "the result keeps this borrow of `{lent}` on every path, so `{place}` cannot change while it lives; return a fresh borrow made after the change instead"
            ),
        }
    }

    fn labeled(&self, diagnostic: Diagnostic, conflicting: &str) -> Diagnostic {
        let diagnostic = diagnostic.with_label(Label::new(self.parts.lent_span, self.lent()));
        match self.parts.later_use {
            Some(span) => diagnostic.with_label(Label::new(
                span,
                format!("{} is used here, after {conflicting}", self.holder()),
            )),
            None => diagnostic,
        }
    }

    fn lent(&self) -> String {
        let lent = format!("{} borrows `{}` here", self.holder(), self.parts.lent_place);
        match &self.parts.holder {
            NamedHolder::EarlierPass(_) => format!("{lent}, on an earlier pass of the loop"),
            NamedHolder::Value(_)
            | NamedHolder::Call
            | NamedHolder::ChangingCall
            | NamedHolder::Result => lent,
        }
    }

    fn holder(&self) -> String {
        match &self.parts.holder {
            NamedHolder::Value(name) | NamedHolder::EarlierPass(name) => format!("`{name}`"),
            NamedHolder::Call | NamedHolder::ChangingCall => "the call".to_string(),
            NamedHolder::Result => "the result".to_string(),
        }
    }
}
