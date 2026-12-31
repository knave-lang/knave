use super::TrialRun;
use crate::diagnostic::{Diagnostic, Diagnostics, HelpReplacement, ProposedEdit, TrialFactsAccess};

type GivenEdit<'d> = (&'d ProposedEdit, &'d Diagnostic);

pub(super) struct GivenEdits<'d> {
    given: Vec<GivenEdit<'d>>,
    run: TrialRun,
}

impl<'d> GivenEdits<'d> {
    pub(super) fn none(found: &Diagnostics) -> Self {
        Self {
            given: Vec::new(),
            run: TrialRun::of(found.clone(), found),
        }
    }

    pub(super) fn followed_by(&self, further: GivenEdit<'d>, run: TrialRun) -> Self {
        Self {
            given: (self.given.iter().copied()).chain([further]).collect(),
            run,
        }
    }

    pub(super) fn edits(&self) -> impl Iterator<Item = &'d ProposedEdit> {
        self.given.iter().map(|(edit, _)| *edit)
    }

    pub(super) fn write_a_parameter_of(&self, edit: &ProposedEdit) -> bool {
        self.edits()
            .any(|given| given.shares_a_parameter_with(edit))
    }

    pub(super) fn fix(&self, error: &Diagnostic) -> bool {
        self.run.fixes(error)
    }

    pub(super) fn settle(&self, error: &Diagnostic) -> bool {
        self.fix(error)
            && TrialFactsAccess::of(error)
                .omission()
                .is_allowed_by(self.edits())
    }

    pub(super) fn advised(&self, error: &Diagnostic) -> Option<Diagnostic> {
        match self.edit_reported_by(error) {
            Some(edit) => Some(
                HelpReplacement::of_each_different(std::iter::once(edit.help()))
                    .applied_to(error.clone()),
            ),
            None => (!self.settle(error)).then(|| error.clone()),
        }
    }

    fn edit_reported_by(&self, error: &Diagnostic) -> Option<&'d ProposedEdit> {
        (self.given.iter())
            .find(|(_, reporter)| std::ptr::eq(*reporter, error))
            .map(|(edit, _)| *edit)
    }
}
