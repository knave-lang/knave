use std::cell::RefCell;

use rustc_hash::FxHashMap;

use crate::types::{CopyRules, SingleInstantiations, Type, TypedProgram};

pub struct KnownCopies<'a> {
    rules: CopyRules<'a>,
    instantiations: &'a SingleInstantiations,
    answers: RefCell<FxHashMap<Type, bool>>,
}

impl<'a> KnownCopies<'a> {
    pub fn of(program: &'a TypedProgram) -> Self {
        Self {
            rules: CopyRules::new(&program.declarations, &program.generics),
            instantiations: &program.ownership.single_instantiations,
            answers: RefCell::default(),
        }
    }

    pub fn rules(&self) -> &CopyRules<'a> {
        &self.rules
    }

    pub fn include(&self, value: &Type) -> bool {
        if let Some(answer) = self.answers.borrow().get(value) {
            return *answer;
        }
        let answer = self.rules.is_copy(&self.instantiations.known_type(value));
        self.answers.borrow_mut().insert(value.clone(), answer);
        answer
    }
}
