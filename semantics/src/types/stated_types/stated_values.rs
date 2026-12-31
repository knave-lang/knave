use std::cell::{RefCell, RefMut};

use super::stating_rules::StatingRules;
use super::type_reading::ValueQuestions;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::typed::{TypedArgument, TypedExpr, TypedLambda};

pub struct StatedValues<'r, R> {
    rules: &'r R,
    function: Span,
    questions: RefCell<Option<ValueQuestions<'r, R>>>,
}

impl<'r, R: StatingRules> StatedValues<'r, R> {
    pub fn in_function(rules: &'r R, function: Span) -> Self {
        Self {
            rules,
            function,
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
            questions.get_or_insert_with(|| ValueQuestions::in_function(self.rules, self.function))
        })
    }
}
