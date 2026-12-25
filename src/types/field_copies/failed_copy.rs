use std::rc::Rc;

use crate::core::BindingId;
use crate::diagnostic::Diagnostic;

pub(super) struct FailedCopy {
    problem: Diagnostic,
    reader: BindingId,
    called_with: Vec<CalledWith>,
}

pub(super) struct CalledWith {
    structs: Vec<String>,
    read: Option<(Rc<str>, String)>,
}

impl FailedCopy {
    pub(super) fn new(problem: Diagnostic, reader: BindingId, called_with: CalledWith) -> Self {
        Self {
            problem,
            reader,
            called_with: vec![called_with],
        }
    }

    pub(super) fn reader(&self) -> BindingId {
        self.reader
    }

    pub(super) fn called_with(&self) -> &[CalledWith] {
        &self.called_with
    }

    pub(super) fn into_problem(self) -> Diagnostic {
        self.problem
    }

    pub(super) fn repeats(&self, other: &Self) -> bool {
        self.problem.primary().span() == other.problem.primary().span()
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
    pub(super) fn new(structs: Vec<String>, read: Option<(Rc<str>, String)>) -> Self {
        Self { structs, read }
    }

    pub(super) fn structs(&self) -> &[String] {
        &self.structs
    }

    pub(super) fn read(&self) -> Option<&(Rc<str>, String)> {
        self.read.as_ref()
    }

    fn add(&mut self, structs: Vec<String>) {
        for name in structs {
            if !self.structs.contains(&name) {
                self.structs.push(name);
            }
        }
    }
}
