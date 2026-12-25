use super::copy_failure::CopyFailure;
use super::failed_copy::{CalledWith, FailedCopy};
use super::problem_cause::ProblemCause;
use crate::core::{BindingArena, Keyword};
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::source::Span;
use crate::types::display::TypeDisplay;
use crate::types::problems::QuotedNames;

pub(in crate::types) struct CopyProblems<'d> {
    bindings: &'d BindingArena,
    display: TypeDisplay<'d>,
    reported: Vec<Span>,
}

impl<'d> CopyProblems<'d> {
    pub(in crate::types) fn new(
        bindings: &'d BindingArena,
        display: TypeDisplay<'d>,
        reported: &Diagnostics,
    ) -> Self {
        let reported = (reported.into_iter()).map(|known| known.primary().span());
        Self {
            bindings,
            display,
            reported: reported.collect(),
        }
    }

    pub(in crate::types) fn of(&self, failures: &[CopyFailure<'_>]) -> Diagnostics {
        let mut merged: Vec<FailedCopy> = Vec::new();
        for failure in failures.iter().filter(|failure| self.is_new(failure)) {
            let failed = self.failed_copy(failure);
            match merged.iter_mut().find(|known| known.repeats(&failed)) {
                Some(known) => known.join(failed),
                None => merged.push(failed),
            }
        }
        (merged.into_iter())
            .map(|failed| self.described(failed))
            .collect()
    }

    fn is_new(&self, failure: &CopyFailure<'_>) -> bool {
        let form = failure.problem.primary().span();
        !self.reported.contains(&form)
    }

    fn failed_copy(&self, failure: &CopyFailure<'_>) -> FailedCopy {
        let cause = ProblemCause::new(self.bindings).of(failure);
        let key = failure.copy.key();
        let structs = cause.map_or(key.owners(), |read| std::slice::from_ref(&read.owner));
        let shown = structs.iter().map(|owner| self.display.show(owner));
        let read = cause.map(|read| (read.field.clone(), self.display.show(&read.read)));
        let called_with = CalledWith::new(shown.collect(), read);
        FailedCopy::new(failure.problem.clone(), key.reader(), called_with)
    }

    fn described(&self, failed: FailedCopy) -> Diagnostic {
        let reader = self.bindings.get(failed.reader()).name();
        let calls: Vec<String> = failed.called_with().iter().map(Self::call).collect();
        let note = format!("`{reader}` is called {}", calls.join(", and "));
        failed.into_problem().with_note(note)
    }

    fn call(called: &CalledWith) -> String {
        let structs = QuotedNames::new(called.structs()).joined_by("and");
        match called.read() {
            Some((field, read)) => format!(
                "with {structs}, whose `{}{field}` reads as `{read}`",
                Keyword::MARKER
            ),
            None => format!("with {structs}"),
        }
    }
}
