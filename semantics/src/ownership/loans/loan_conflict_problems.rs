use super::conflict_parts::{ConflictParts, NamedHolder};
use super::conflict_wording::ConflictWording;
use super::drops::DropPlace;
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
        let (place, holder) = (&self.parts.place, self.holder());
        self.labeled(
            Diagnostic::error(
                DiagnosticCode::CONFLICTS_WITH_LOAN,
                format!("`{place}` is borrowed while {holder} still borrows it as `mut`"),
                Label::new(
                    self.parts.access_span,
                    format!("`{place}` is borrowed here"),
                ),
            ),
            "this borrow",
        )
        .with_help(self.finishing_help("borrowing"))
    }
}

impl LoanConflictProblems {
    pub fn new(parts: ConflictParts) -> Self {
        Self { parts }
    }

    fn help(&self, acting: &str) -> String {
        let finishing = self.finishing_help(acting);
        match &self.parts.holder {
            NamedHolder::Value(_) | NamedHolder::EarlierPass(_) | NamedHolder::Dropped { .. } => {
                format!(
                    "{finishing}, or copy what you need out of `{}` first",
                    self.parts.lent_place
                )
            }
            NamedHolder::Call | NamedHolder::Result => finishing,
        }
    }

    fn finishing_help(&self, acting: &str) -> String {
        let (place, lent) = (&self.parts.place, &self.parts.lent_place);
        match &self.parts.holder {
            NamedHolder::Value(_) | NamedHolder::EarlierPass(_) => {
                format!("finish using {} before {acting} `{place}`", self.holder())
            }
            NamedHolder::Dropped { .. } => format!(
                "end the scope of {} before {acting} `{place}`, with a `let` around its uses",
                self.holder()
            ),
            NamedHolder::Call => {
                format!("bind a `clone` of `{lent}` to a local before the call, and pass the local")
            }
            NamedHolder::Result => format!(
                "the result keeps this borrow of `{lent}` on every path, so `{place}` cannot change while it lives; return a fresh borrow made after the change instead"
            ),
        }
    }

    fn labeled(&self, diagnostic: Diagnostic, conflicting: &str) -> Diagnostic {
        let lent = Label::new(self.parts.lent_span, self.lent());
        let diagnostic = self.dropped(diagnostic.with_label(lent), conflicting);
        match self.parts.later_use {
            Some(span) => diagnostic.with_label(Label::new(
                span,
                format!("{} is used here, after {conflicting}", self.holder()),
            )),
            None => diagnostic,
        }
    }

    fn dropped(&self, diagnostic: Diagnostic, conflicting: &str) -> Diagnostic {
        let NamedHolder::Dropped { name, bound, place } = &self.parts.holder else {
            return diagnostic;
        };
        let explained = diagnostic.with_note(format!(
            "dropping `{name}` runs a destructor, which can still use `{}`",
            self.parts.lent_place
        ));
        let label = match place {
            Some(DropPlace::Recur(recur)) => Some((
                *recur,
                format!("this `recur` drops `{name}`, after {conflicting}"),
            )),
            Some(DropPlace::Assignment(assigned)) => Some((
                *assigned,
                format!("`set!` drops the old value of `{name}` here, after {conflicting}"),
            )),
            Some(DropPlace::Stop(template)) => Some((
                *template,
                format!("this stops the program and can drop `{name}`, after {conflicting}"),
            )),
            Some(DropPlace::EndOfScope) | None => (*bound).map(|bound| {
                let wording = "is dropped at the end of its scope";
                (bound, format!("`{name}` {wording}, after {conflicting}"))
            }),
        };
        match label {
            Some((span, wording)) => explained.with_label(Label::new(span, wording)),
            None => explained,
        }
    }

    fn lent(&self) -> String {
        let lent = format!("{} borrows `{}` here", self.holder(), self.parts.lent_place);
        match &self.parts.holder {
            NamedHolder::EarlierPass(_) => format!("{lent}, on an earlier pass of the loop"),
            NamedHolder::Value(_)
            | NamedHolder::Dropped { .. }
            | NamedHolder::Call
            | NamedHolder::Result => lent,
        }
    }

    fn holder(&self) -> String {
        match &self.parts.holder {
            NamedHolder::Value(name)
            | NamedHolder::EarlierPass(name)
            | NamedHolder::Dropped { name, .. } => format!("`{name}`"),
            NamedHolder::Call => "the call".to_string(),
            NamedHolder::Result => "the result".to_string(),
        }
    }
}
