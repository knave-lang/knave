use std::cell::{RefCell, RefMut};

use super::stating_rules::StatingRules;
use super::type_reading::{SettledCalls, ValueQuestions};
use crate::core::BindingId;
use crate::types::typed::{TypedArgument, TypedExpr, TypedLambda};

pub struct StatedValues<'r, R> {
    rules: &'r R,
    settled_calls: &'r SettledCalls,
    questions: RefCell<Option<Box<ValueQuestions<'r, R>>>>,
}

impl<'r, R: StatingRules> StatedValues<'r, R> {
    pub fn new(rules: &'r R, settled_calls: &'r SettledCalls) -> Self {
        Self {
            rules,
            settled_calls,
            questions: RefCell::new(None),
        }
    }

    pub fn include(&self, value: &TypedExpr) -> bool {
        self.questions().states_every_part_of(value)
    }

    pub fn include_each_argument(&self, callee: &TypedExpr, arguments: &[TypedArgument]) -> bool {
        self.questions().states_each_argument(callee, arguments)
    }

    pub fn include_parameter(&self, parameter: BindingId) -> bool {
        self.questions().states_local(parameter)
    }

    pub fn enter_closure(&self, closure: &TypedLambda) {
        self.questions().enter_closure(closure);
    }

    fn questions(&self) -> RefMut<'_, ValueQuestions<'r, R>> {
        RefMut::map(self.questions.borrow_mut(), |questions| {
            questions
                .get_or_insert_with(|| {
                    Box::new(ValueQuestions::new(self.rules, self.settled_calls))
                })
                .as_mut()
        })
    }
}
