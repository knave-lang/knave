use std::rc::Rc;

use crate::core::BindingId;
use crate::diagnostic::Diagnostic;

pub(in crate::types::field_copies) struct FailedCopy {
    problem: Diagnostic,
    reader: BindingId,
    called_with: Vec<CalledWith>,
}

pub(in crate::types::field_copies) struct CalledWith {
    structs: Vec<String>,
    read: Option<(Rc<str>, String)>,
}

impl FailedCopy {
    pub(in crate::types::field_copies) fn new(
        problem: Diagnostic,
        reader: BindingId,
        called_with: CalledWith,
    ) -> Self {
        Self {
            problem,
            reader,
            called_with: vec![called_with],
        }
    }

    pub(in crate::types::field_copies) fn reader(&self) -> BindingId {
        self.reader
    }

    pub(in crate::types::field_copies) fn called_with(&self) -> &[CalledWith] {
        &self.called_with
    }

    pub(in crate::types::field_copies) fn into_problem(self) -> Diagnostic {
        self.problem
    }

    pub(in crate::types::field_copies) fn repeats(&self, other: &Self) -> bool {
        self.problem.primary().span() == other.problem.primary().span()
    }

    pub(in crate::types::field_copies) fn join(&mut self, other: Self) {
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
    pub(in crate::types::field_copies) fn new(
        structs: Vec<String>,
        read: Option<(Rc<str>, String)>,
    ) -> Self {
        let mut called = Self {
            structs: Vec::new(),
            read,
        };
        called.add(structs);
        called
    }

    pub(in crate::types::field_copies) fn structs(&self) -> &[String] {
        &self.structs
    }

    pub(in crate::types::field_copies) fn read(&self) -> Option<&(Rc<str>, String)> {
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

#[cfg(test)]
mod tests {
    use super::CalledWith;

    #[test]
    fn a_struct_that_two_parameters_receive_is_named_once_in_order_of_first_use() {
        let owners = ["film", "badge", "film"].map(String::from);
        let called_with = CalledWith::new(owners.to_vec(), None);
        assert_eq!(called_with.structs(), ["film", "badge"]);
    }
}
