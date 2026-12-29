use super::lending_parameter::LendingParameter;
use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::ownership::dropped_value::DroppedValue;
use crate::ownership::dropped_value_problems::DroppedValueProblems;
use crate::source::Span;

pub struct OutlivedBorrow {
    pub borrowed: Span,
    pub dropped: DroppedValue,
    pub name: Option<String>,
    pub taken: Option<LendingParameter>,
    pub kept: KeptBorrow,
}

pub enum KeptBorrow {
    Value,
    Local { name: String, used: Span },
}

pub struct OutlivedBorrowProblems;

impl OutlivedBorrowProblems {
    pub fn outlived(borrow: OutlivedBorrow) -> Diagnostic {
        let value = Self::value(&borrow);
        let diagnostic = Diagnostic::error(
            DiagnosticCode::OUTLIVED_VALUE,
            format!("{value} is dropped while a borrow of it is still in use"),
            Label::new(borrow.borrowed, Self::borrowed_label(&borrow)),
        );
        Self::other_labels(&borrow)
            .into_iter()
            .fold(diagnostic, Diagnostic::with_label)
            .with_help(Self::help(&borrow))
    }

    fn value(borrow: &OutlivedBorrow) -> String {
        match &borrow.name {
            Some(name) => format!("`{name}`"),
            None => DroppedValueProblems::noun(&borrow.dropped).to_string(),
        }
    }

    fn borrowed_label(borrow: &OutlivedBorrow) -> String {
        let borrowed = match &borrow.name {
            Some(name) => format!("this borrows `{name}`"),
            None => "this temporary value is dropped before its borrow ends".to_string(),
        };
        match Self::parameter_at(borrow, borrow.borrowed) {
            Some(taken) => format!("{borrowed}, and {}", Self::reaches_result(taken)),
            None => borrowed,
        }
    }

    fn other_labels(borrow: &OutlivedBorrow) -> Vec<Label> {
        let dropped = (borrow.name.is_some()).then(|| DroppedValueProblems::label(&borrow.dropped));
        let taken = (borrow.taken.as_ref())
            .filter(|taken| taken.argument != borrow.borrowed)
            .map(|taken| Label::new(taken.argument, Self::reaches_result(taken)));
        dropped
            .into_iter()
            .chain(taken)
            .chain(Self::later_use(borrow))
            .collect()
    }

    fn parameter_at(borrow: &OutlivedBorrow, span: Span) -> Option<&LendingParameter> {
        borrow.taken.as_ref().filter(|taken| taken.argument == span)
    }

    fn reaches_result(taken: &LendingParameter) -> String {
        format!(
            "the result of `{}` borrows from its parameter `{}`",
            taken.function, taken.parameter
        )
    }

    fn later_use(borrow: &OutlivedBorrow) -> Option<Label> {
        match &borrow.kept {
            KeptBorrow::Value => None,
            KeptBorrow::Local { used, .. } if used.contains(borrow.borrowed) => None,
            KeptBorrow::Local { name, used } => Some(Label::new(
                *used,
                format!("`{name}` still holds the borrow here"),
            )),
        }
    }

    fn help(borrow: &OutlivedBorrow) -> String {
        match &borrow.name {
            Some(name) => format!(
                "bind `{name}` outside the block that drops it, or keep an owned copy instead of the borrow"
            ),
            None => "bind the value to a `local` that lives as long as the borrow, or keep an owned copy instead of the borrow".to_string(),
        }
    }
}
