use super::failed_copy::FailedCopy;
use super::planned_copy::PlannedCopy;
use crate::core::{BindingArena, Keyword};
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::types::display::TypeDisplay;

pub(in crate::types) struct CopyProblems<'d> {
    bindings: &'d BindingArena,
    display: TypeDisplay<'d>,
    failed: Vec<FailedCopy>,
}

impl<'d> CopyProblems<'d> {
    pub(in crate::types) fn new(bindings: &'d BindingArena, display: TypeDisplay<'d>) -> Self {
        Self {
            bindings,
            display,
            failed: Vec::new(),
        }
    }

    pub(in crate::types) fn add(&mut self, copy: &PlannedCopy, problems: &Diagnostics) {
        for problem in problems {
            let failed = self.failed_copy(copy, problem);
            match self.failed.iter_mut().find(|known| known.repeats(&failed)) {
                Some(known) => known.join(failed),
                None => self.failed.push(failed),
            }
        }
    }

    pub(in crate::types) fn into_diagnostics(self) -> Diagnostics {
        self.failed.into_iter().map(Self::reported).collect()
    }

    fn failed_copy(&self, copy: &PlannedCopy, problem: &Diagnostic) -> FailedCopy {
        let read = copy.read_within(problem.primary().span());
        FailedCopy {
            problem: problem.clone(),
            reader: self.bindings.get(copy.key.reader).name().to_string(),
            owners: read
                .map(|read| self.display.show(&read.owner))
                .into_iter()
                .collect(),
            read: read.map(|read| (read.field.clone(), self.display.show(&read.read))),
        }
    }

    fn reported(failed: FailedCopy) -> Diagnostic {
        let Some((field, read)) = &failed.read else {
            return failed.problem;
        };
        let note = format!(
            "`{}` is called with {}, whose `{}{field}` reads as `{read}`",
            failed.reader,
            Self::listed(&failed.owners),
            Keyword::MARKER,
        );
        failed.problem.with_note(note)
    }

    fn listed(owners: &[String]) -> String {
        let shown: Vec<String> = owners.iter().map(|owner| format!("`{owner}`")).collect();
        match shown.split_last() {
            Some((last, [])) => last.clone(),
            Some((last, others)) => format!("{} and {last}", others.join(", ")),
            None => String::new(),
        }
    }
}
