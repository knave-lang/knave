use super::conflict_parts::{ConflictParts, NamedHolder};
use super::conflict_wording::ConflictWording;
use super::later_use::LaterUse;
use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::types::HiddenValues;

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
        .with_help(match self.parts.holder {
            NamedHolder::ClosureInCall => format!(
                "change `{place}` before or after the call, or in only one argument of the call"
            ),
            _ => self.help("changing"),
        })
    }

    fn moved_while_lent(&self) -> Diagnostic {
        self.moved(format!("`{}` moves here", self.parts.place))
    }

    fn captured_while_lent(&self) -> Diagnostic {
        self.moved(format!(
            "the closure uses `{}` here, so it takes the value when it is made",
            self.parts.place
        ))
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
        .with_help(self.reading_help("borrowing"))
    }

    fn dropped_while_lent(&self) -> Diagnostic {
        let place = &self.parts.place;
        Diagnostic::error(
            DiagnosticCode::LOCAL_BORROW,
            format!("`{place}` is dropped while a closure still borrows it"),
            Label::new(
                self.parts.lent_span,
                format!("the closure borrows `{}` here", self.parts.lent_place),
            ),
        )
        .with_label(Label::new(
            self.parts.access_span,
            format!("`{place}` is dropped at the end of its block"),
        ))
        .with_help(format!(
            "bind `{place}` before the block, or use the closure inside the block"
        ))
    }

    fn read_while_lent_as_mut(&self) -> Diagnostic {
        let (place, holder) = (&self.parts.place, self.holder());
        self.labeled(
            Diagnostic::error(
                DiagnosticCode::CONFLICTS_WITH_LOAN,
                format!("`{place}` is read while {holder} still borrows it as `mut`"),
                Label::new(self.parts.access_span, format!("`{place}` is read here")),
            ),
            "this read",
        )
        .with_help(self.reading_help("reading"))
    }
}

impl LoanConflictProblems {
    pub fn new(parts: ConflictParts) -> Self {
        Self { parts }
    }

    fn moved(&self, taking: String) -> Diagnostic {
        let (place, holder) = (&self.parts.place, self.holder());
        self.labeled(
            Diagnostic::error(
                DiagnosticCode::MOVED_WHILE_LENT,
                format!("`{place}` moves while {holder} still borrows it"),
                Label::new(self.parts.access_span, taking),
            ),
            "the move",
        )
        .with_help(self.help("moving"))
    }

    fn holder(&self) -> String {
        match &self.parts.holder {
            NamedHolder::Value(name) => format!("`{name}`"),
            NamedHolder::Call => "the call".to_string(),
            NamedHolder::ClosureInCall => "a closure in the call".to_string(),
            NamedHolder::Result => "the result".to_string(),
        }
    }

    fn help(&self, acting: &str) -> String {
        let finishing = self.finishing_help(acting);
        match &self.parts.holder {
            NamedHolder::Value(_) if self.is_dropped_later() => finishing,
            NamedHolder::Value(_) => format!(
                "{finishing}, or copy what you need out of `{}` first",
                self.parts.lent_place
            ),
            NamedHolder::Call | NamedHolder::ClosureInCall | NamedHolder::Result => finishing,
        }
    }

    fn reading_help(&self, acting: &str) -> String {
        match &self.parts.holder {
            NamedHolder::ClosureInCall => format!(
                "bind what you need from `{}` to a local before the call, and pass the local",
                self.parts.place
            ),
            _ => self.finishing_help(acting),
        }
    }

    fn finishing_help(&self, acting: &str) -> String {
        let (place, lent) = (&self.parts.place, &self.parts.lent_place);
        match &self.parts.holder {
            NamedHolder::Value(_) if self.is_dropped_later() => format!(
                "bind {} in a block that ends before {acting} `{place}`",
                self.holder()
            ),
            NamedHolder::Value(_) => {
                format!("finish using {} before {acting} `{place}`", self.holder())
            }
            NamedHolder::Call | NamedHolder::ClosureInCall => {
                format!("bind a `clone` of `{lent}` to a local before the call, and pass the local")
            }
            NamedHolder::Result => format!(
                "the result keeps this borrow of `{lent}` on every path, so `{place}` cannot change while it lives; return a fresh borrow made after the change instead"
            ),
        }
    }

    fn is_dropped_later(&self) -> bool {
        matches!(self.parts.later_use, Some(LaterUse::Dropped(_)))
    }

    fn labeled(&self, diagnostic: Diagnostic, conflicting: &str) -> Diagnostic {
        let lent = Label::new(
            self.parts.lent_span,
            format!("{} borrows `{}` here", self.holder(), self.parts.lent_place),
        );
        let diagnostic = diagnostic.with_label(lent);
        match self.parts.later_use {
            Some(LaterUse::Read(span)) => diagnostic.with_label(Label::new(
                span,
                format!("{} is used here, after {conflicting}", self.holder()),
            )),
            Some(LaterUse::Dropped(hidden)) => diagnostic.with_note(format!(
                "{} holds {}, so it borrows `{}` until its block ends",
                self.holder(),
                Self::returned(hidden),
                self.parts.lent_place
            )),
            None => diagnostic,
        }
    }

    fn returned(hidden: HiddenValues) -> &'static str {
        match hidden {
            HiddenValues::Closures => "a closure that a function returned",
            HiddenValues::Iterators => "an iterator that a function returned",
            HiddenValues::ClosuresAndIterators => {
                "a closure and an iterator that functions returned"
            }
        }
    }
}
