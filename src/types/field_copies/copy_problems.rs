use super::copy_failure::CopyFailure;
use super::failed_copy::{CalledWith, FailedCopy};
use super::problem_cause::ProblemCause;
use crate::core::{BindingArena, Keyword};
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::source::Span;
use crate::types::display::TypeDisplay;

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
        !(self.reported.iter()).any(|known| known.contains(form) || form.contains(*known))
    }

    fn failed_copy(&self, failure: &CopyFailure<'_>) -> FailedCopy {
        let cause = ProblemCause::new(self.bindings).of(failure);
        let owners = &failure.copy.key.owners;
        let structs = cause.map_or(owners.as_slice(), |read| std::slice::from_ref(&read.owner));
        FailedCopy {
            problem: failure.problem.clone(),
            reader: failure.copy.key.reader,
            called_with: vec![CalledWith {
                structs: (structs.iter())
                    .map(|owner| self.display.show(owner))
                    .collect(),
                read: cause.map(|read| (read.field.clone(), self.display.show(&read.read))),
            }],
        }
    }

    fn described(&self, failed: FailedCopy) -> Diagnostic {
        let reader = self.bindings.get(failed.reader).name();
        let calls: Vec<String> = failed.called_with.iter().map(Self::call).collect();
        let note = format!("`{reader}` is called {}", calls.join(", and "));
        failed.problem.with_note(note)
    }

    fn call(called: &CalledWith) -> String {
        let structs = Self::listed(&called.structs);
        match &called.read {
            Some((field, read)) => format!(
                "with {structs}, whose `{}{field}` reads as `{read}`",
                Keyword::MARKER
            ),
            None => format!("with {structs}"),
        }
    }

    fn listed(structs: &[String]) -> String {
        let shown: Vec<String> = structs.iter().map(|name| format!("`{name}`")).collect();
        match shown.split_last() {
            Some((last, [])) => last.clone(),
            Some((last, others)) => format!("{} and {last}", others.join(", ")),
            None => String::new(),
        }
    }
}
