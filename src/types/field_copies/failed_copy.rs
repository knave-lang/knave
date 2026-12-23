use std::rc::Rc;

use crate::core::BindingId;
use crate::diagnostic::Diagnostic;

pub(super) struct FailedCopy {
    pub(super) problem: Diagnostic,
    pub(super) reader: BindingId,
    pub(super) called_with: Vec<CalledWith>,
}

pub(super) struct CalledWith {
    pub(super) structs: Vec<String>,
    pub(super) read: Option<(Rc<str>, String)>,
}

impl FailedCopy {
    pub(super) fn repeats(&self, other: &Self) -> bool {
        self.reader == other.reader
            && self.problem.primary().span() == other.problem.primary().span()
    }

    pub(super) fn join(&mut self, other: Self) {
        for called in other.called_with {
            let known = self.called_with.iter_mut();
            match known.into_iter().find(|known| known.read == called.read) {
                Some(known) => known.add(called.structs),
                None => self.called_with.push(called),
            }
        }
    }
}

impl CalledWith {
    fn add(&mut self, structs: Vec<String>) {
        for name in structs {
            if !self.structs.contains(&name) {
                self.structs.push(name);
            }
        }
    }
}
