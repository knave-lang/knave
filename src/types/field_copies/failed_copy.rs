use std::rc::Rc;

use crate::diagnostic::Diagnostic;

pub(super) struct FailedCopy {
    pub(super) problem: Diagnostic,
    pub(super) reader: String,
    pub(super) owners: Vec<String>,
    pub(super) read: Option<(Rc<str>, String)>,
}

impl FailedCopy {
    pub(super) fn repeats(&self, other: &Self) -> bool {
        self.reader == other.reader
            && self.read == other.read
            && self.problem.code() == other.problem.code()
            && self.problem.title() == other.problem.title()
            && self.problem.labels().eq(other.problem.labels())
    }

    pub(super) fn join(&mut self, other: Self) {
        for owner in other.owners {
            if !self.owners.contains(&owner) {
                self.owners.push(owner);
            }
        }
    }
}
