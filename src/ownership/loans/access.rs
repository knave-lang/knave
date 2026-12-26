use super::conflict_wording::ConflictWording;
use crate::diagnostic::Diagnostic;

pub trait Access {
    fn verb(&self) -> &'static str;
    fn excludes_shared_loans(&self) -> bool;
    fn spares_written_borrows(&self) -> bool {
        false
    }
    fn spares_opaque_results(&self) -> bool {
        false
    }
    fn is_a_capture(&self) -> bool {
        false
    }
    fn conflict(&self, wording: &dyn ConflictWording) -> Diagnostic;
}

pub struct Change;

pub struct Move;

pub struct Capture;

pub struct PossibleMove;

pub struct Borrowing;

pub struct Copying;

impl Access for Change {
    fn verb(&self) -> &'static str {
        "change"
    }

    fn excludes_shared_loans(&self) -> bool {
        true
    }

    fn conflict(&self, wording: &dyn ConflictWording) -> Diagnostic {
        wording.changed_while_lent()
    }
}

impl Access for Move {
    fn verb(&self) -> &'static str {
        "move"
    }

    fn excludes_shared_loans(&self) -> bool {
        true
    }

    fn conflict(&self, wording: &dyn ConflictWording) -> Diagnostic {
        wording.moved_while_lent()
    }
}

impl Access for Capture {
    fn verb(&self) -> &'static str {
        "move"
    }

    fn excludes_shared_loans(&self) -> bool {
        true
    }

    fn is_a_capture(&self) -> bool {
        true
    }

    fn conflict(&self, wording: &dyn ConflictWording) -> Diagnostic {
        wording.captured_while_lent()
    }
}

impl Access for PossibleMove {
    fn verb(&self) -> &'static str {
        Move.verb()
    }

    fn excludes_shared_loans(&self) -> bool {
        Move.excludes_shared_loans()
    }

    fn spares_opaque_results(&self) -> bool {
        true
    }

    fn conflict(&self, wording: &dyn ConflictWording) -> Diagnostic {
        Move.conflict(wording)
    }
}

impl Access for Borrowing {
    fn verb(&self) -> &'static str {
        "borrow"
    }

    fn excludes_shared_loans(&self) -> bool {
        false
    }

    fn conflict(&self, wording: &dyn ConflictWording) -> Diagnostic {
        wording.borrowed_while_lent_as_mut()
    }
}

impl Access for Copying {
    fn verb(&self) -> &'static str {
        "copy"
    }

    fn excludes_shared_loans(&self) -> bool {
        false
    }

    fn conflict(&self, wording: &dyn ConflictWording) -> Diagnostic {
        wording.read_while_lent_as_mut()
    }
}

pub struct Drop;

impl Access for Drop {
    fn verb(&self) -> &'static str {
        "drop"
    }

    fn excludes_shared_loans(&self) -> bool {
        true
    }

    fn spares_written_borrows(&self) -> bool {
        true
    }

    fn conflict(&self, wording: &dyn ConflictWording) -> Diagnostic {
        wording.dropped_while_lent()
    }
}
