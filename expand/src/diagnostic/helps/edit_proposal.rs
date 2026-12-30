use super::ProposedEdits;
use crate::diagnostic::Diagnostic;

pub struct EditProposal;

impl EditProposal {
    pub fn added_to(mut diagnostic: Diagnostic, edits: ProposedEdits) -> Diagnostic {
        diagnostic.report.proposed_edits = edits;
        diagnostic
    }

    pub fn of(diagnostic: &Diagnostic) -> &ProposedEdits {
        &diagnostic.report.proposed_edits
    }
}
