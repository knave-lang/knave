use super::closure_tie::{ClosureTie, TiedLifetime};
use super::short_borrow::ShortBorrow;
use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::ownership::dropped_value_problems::DroppedValueProblems;
use crate::source::Span;

pub struct ClosureArgumentProblems<'n> {
    called: &'n str,
    tie: &'n ClosureTie,
}

impl<'n> ClosureArgumentProblems<'n> {
    pub fn new(called: &'n str, tie: &'n ClosureTie) -> Self {
        Self { called, tie }
    }

    pub fn short_borrow(&self, closure: Span, short: &ShortBorrow) -> Diagnostic {
        let borrowed = Self::noun(short);
        Diagnostic::error(
            DiagnosticCode::LENT_LOCAL_BORROW,
            format!(
                "cannot pass a closure that returns a borrow of {borrowed} to `{}`",
                self.called
            ),
            Label::new(
                closure,
                format!("this closure returns a borrow of {borrowed}"),
            ),
        )
        .with_label(Self::source_label(short))
        .with_label(Label::new(self.tie.parameter, self.requirement()))
        .with_help(self.help())
    }

    fn noun(short: &ShortBorrow) -> &'static str {
        match short {
            ShortBorrow::Dropped(dropped) => DroppedValueProblems::noun(dropped),
            ShortBorrow::Parameter(_) => "a parameter",
        }
    }

    fn source_label(short: &ShortBorrow) -> Label {
        match short {
            ShortBorrow::Dropped(dropped) => DroppedValueProblems::label(dropped),
            ShortBorrow::Parameter(parameter) => Label::new(
                *parameter,
                "the borrow in this parameter may not live long enough",
            ),
        }
    }

    fn requirement(&self) -> String {
        match self.tie.lifetime {
            TiedLifetime::Enclosing => format!(
                "`{}` needs a closure whose result outlives the function that calls it",
                self.called
            ),
            TiedLifetime::EveryCaller => format!(
                "`{}` needs a closure whose result borrows only from its arguments",
                self.called
            ),
        }
    }

    fn help(&self) -> String {
        match self.tie.lifetime {
            TiedLifetime::Enclosing => format!(
                "define `{}` with `defn`, where the closure's result can borrow from a captured value",
                self.called
            ),
            TiedLifetime::EveryCaller => {
                "return a value from the closure that borrows nothing it captures".to_string()
            }
        }
    }
}
