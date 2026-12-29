use super::conflict_wording::ConflictWording;
use crate::diagnostic::Diagnostic;

pub trait Access {
    fn verb(&self) -> &'static str;
    fn excludes_shared_loans(&self) -> bool;
    fn spares_all_but_borrowing_captures(&self) -> bool {
        false
    }
    fn spares_opaque_results(&self) -> bool {
        false
    }
    fn depends_on_emitted_closure_kinds(&self) -> bool {
        false
    }
    fn spares_enclosed_loans(&self) -> bool {
        false
    }
    fn conflict(&self, wording: &dyn ConflictWording) -> Diagnostic;
}

pub struct Change;

pub struct Move;

pub struct Capture;

pub struct Possible(&'static dyn Access);

impl Possible {
    pub const MOVE: Self = Self(&Move);
    pub const CHANGE: Self = Self(&Change);
}

pub struct UnstatedMove;

pub struct Borrowing;

pub struct CopiedRead;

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

    fn conflict(&self, wording: &dyn ConflictWording) -> Diagnostic {
        wording.captured_while_lent()
    }
}

impl Access for Possible {
    fn verb(&self) -> &'static str {
        self.0.verb()
    }

    fn excludes_shared_loans(&self) -> bool {
        self.0.excludes_shared_loans()
    }

    fn spares_opaque_results(&self) -> bool {
        true
    }

    fn conflict(&self, wording: &dyn ConflictWording) -> Diagnostic {
        self.0.conflict(wording)
    }
}

impl Access for UnstatedMove {
    fn verb(&self) -> &'static str {
        Move.verb()
    }

    fn excludes_shared_loans(&self) -> bool {
        Move.excludes_shared_loans()
    }

    fn spares_enclosed_loans(&self) -> bool {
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

impl Access for CopiedRead {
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

    fn spares_all_but_borrowing_captures(&self) -> bool {
        true
    }

    fn depends_on_emitted_closure_kinds(&self) -> bool {
        true
    }

    fn conflict(&self, wording: &dyn ConflictWording) -> Diagnostic {
        wording.dropped_while_lent()
    }
}
