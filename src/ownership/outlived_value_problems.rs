use super::loans::{
    Keeper, KeptBorrow, KeptLoan, LentPlace, LentTemporaryValue, TemporaryBorrower, YieldingForm,
};
use crate::core::BindingArena;
use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::source::Span;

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

    pub fn kept(&self, kept: &KeptLoan<'_>) -> Diagnostic {
        match kept.lent {
            KeptBorrow::Temporary(temporary) => self.kept_temporary(temporary, kept.keeper),
            KeptBorrow::Argument { stored, parameter } => {
                self.kept_argument(stored, parameter, kept.keeper)
            }
            KeptBorrow::Local { place, owner, .. } => self.kept_local(place, owner, kept.keeper),
        }
    }

    fn kept_temporary(&self, temporary: LentTemporaryValue, keeper: Keeper) -> Diagnostic {
        let keeper = self.named(keeper);
        let error = Diagnostic::error(
            DiagnosticCode::KEPT_TEMPORARY_ARGUMENT,
            format!("{keeper} keeps a borrow of a temporary"),
            Label::new(
                temporary.built,
                format!("this temporary is dropped while {keeper} still borrows it"),
            ),
        );
        Self::explained(error, temporary)
    }

    fn kept_local(&self, place: LentPlace<'_>, owner: Span, keeper: Keeper) -> Diagnostic {
        let keeper = self.named(keeper);
        Diagnostic::error(
            DiagnosticCode::KEPT_TEMPORARY_ARGUMENT,
            format!("{keeper} keeps a borrow of a local value"),
            Label::new(
                place.span(),
                format!("this value is dropped while {keeper} still borrows it"),
            ),
        )
        .with_label(Label::new(owner, "this owns the value"))
        .with_help(format!(
            "store a copy with `(clone ...)`, so {keeper} owns its values"
        ))
    }

    fn kept_argument(&self, stored: Span, parameter: Span, keeper: Keeper) -> Diagnostic {
        let keeper = self.named(keeper);
        Diagnostic::error(
            DiagnosticCode::KEPT_TEMPORARY_ARGUMENT,
            format!("{keeper} keeps a borrow of a closure's argument"),
            Label::new(
                stored,
                format!("{keeper} still holds this borrow after the closure returns"),
            ),
        )
        .with_label(Label::new(
            parameter,
            "the closure borrows this argument only while it runs",
        ))
        .with_help(format!(
            "store an owned copy, with `(str ...)` for text or `(clone ...)` for another value, so {keeper} owns its values"
        ))
    }

    fn named(&self, keeper: Keeper) -> String {
        match keeper {
            Keeper::Value(value) => format!("`{}`", self.bindings.get(value).name()),
            Keeper::Form(YieldingForm::Block) => "the block's result".to_string(),
            Keeper::Form(YieldingForm::Branch) => "the branch's result".to_string(),
            Keeper::Form(YieldingForm::Loop) => "the loop's result".to_string(),
        }
    }

    fn explained(error: Diagnostic, temporary: LentTemporaryValue) -> Diagnostic {
        match temporary.borrower {
            TemporaryBorrower::Reference(call) => Self::lent_to_a_call(error, call).with_help(
                "copy the result of the call with `(clone ...)`, so it owns its value",
            ),
            TemporaryBorrower::Holder(call) => Self::lent_to_a_call(error, call).with_help(
                "pass a copy of each borrowed argument with `(clone ...)`, so the result owns its values",
            ),
            TemporaryBorrower::Item(call) => Self::lent_to_a_call(error, call).with_help(
                "copy the borrowed item with `(clone ...)`, so the copy owns its value",
            ),
            TemporaryBorrower::WrittenRef => error.with_help(
                "pass each new value without `ref`, so the parameter owns its value",
            ),
        }
    }

    fn lent_to_a_call(error: Diagnostic, call: Span) -> Diagnostic {
        error.with_label(Label::new(
            call,
            "the result of this call borrows the temporary",
        ))
    }
}
