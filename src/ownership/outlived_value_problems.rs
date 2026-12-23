use super::dropped_value::DroppedValue;
use super::loans::{KeptLoan, LentTemporaryValue, LoanHolder, StoredPlace};
use crate::core::BindingArena;
use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};

pub struct OutlivedValueProblems<'b> {
    bindings: &'b BindingArena,
}

impl<'b> OutlivedValueProblems<'b> {
    pub fn new(bindings: &'b BindingArena) -> Self {
        Self { bindings }
    }

    pub fn returned(&self, temporary: LentTemporaryValue) -> Diagnostic {
        let title = "cannot return a borrow of a temporary value";
        let label = "this temporary value is dropped when the function returns";
        let error = Diagnostic::error(
            DiagnosticCode::LOCAL_BORROW,
            title,
            Label::new(temporary.built, label),
        );
        Self::explained(error, temporary)
    }

    pub fn kept(&self, kept: &KeptLoan) -> Diagnostic {
        let keeper = self.keeper(kept.holder);
        let error = Diagnostic::error(
            DiagnosticCode::KEPT_TEMPORARY_ARGUMENT,
            format!("{keeper} keeps a borrow of a temporary"),
            Label::new(
                kept.temporary.built,
                format!("this temporary is dropped while {keeper} still borrows it"),
            ),
        );
        Self::explained(error, kept.temporary)
    }

    pub fn stored(&self, stored: &StoredPlace<'_>, dropped: &DroppedValue) -> Diagnostic {
        let target = self.bindings.get(stored.target).name();
        Diagnostic::error(
            DiagnosticCode::KEPT_TEMPORARY_ARGUMENT,
            format!("`{target}` keeps a borrow of a local value"),
            Label::new(
                stored.place.span(),
                format!("this value is dropped while `{target}` still borrows it"),
            ),
        )
        .with_label(Label::new(dropped.span(), "this owns the value"))
        .with_help(format!(
            "store a copy with `(clone ...)`, so `{target}` owns its values"
        ))
    }

    fn keeper(&self, holder: LoanHolder) -> String {
        match holder.value() {
            Some(value) => format!("`{}`", self.bindings.get(value).name()),
            None => "the loop's result".to_string(),
        }
    }

    fn explained(error: Diagnostic, temporary: LentTemporaryValue) -> Diagnostic {
        let help = if temporary.result_is_a_reference {
            "copy the result of the call with `(clone ...)`, so it owns its value"
        } else {
            "pass a copy of each borrowed argument with `(clone ...)`, so the result owns its values"
        };
        error
            .with_label(Label::new(
                temporary.borrower,
                "the result of this call borrows the temporary",
            ))
            .with_help(help)
    }
}
