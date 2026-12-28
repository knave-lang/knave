use rustc_hash::{FxHashMap, FxHashSet};

use super::emitted_value::EmittedValue;
use super::returned_argument::ReturnedArgument;
use super::returned_arguments::ReturnedArguments;
use super::returned_callback::ReturnedCallback;
use super::returned_calls::ReturnedCalls;
use super::returned_values::ReturnedValues;
use super::returning_function::{FunctionForm, ReturningFunction};
use super::unread_arguments::UnreadArguments;
use crate::core::BindingId;
use crate::types::{PassedCall, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedStructExpr};

pub struct ReturnedWalk<'w, 'p> {
    calls: &'w ReturnedCalls<'p>,
    values: &'w ReturnedValues<'p>,
    form: FunctionForm,
    bound: FxHashMap<BindingId, &'p TypedExpr>,
    unread: UnreadArguments<'p>,
    followed: FxHashSet<BindingId>,
    temporaries: Vec<&'p TypedExpr>,
}

impl<'w, 'p> ReturnedWalk<'w, 'p> {
    pub fn within(
        function: ReturningFunction<'p>,
        calls: &'w ReturnedCalls<'p>,
        values: &'w ReturnedValues<'p>,
    ) -> Self {
        Self {
            calls,
            values,
            form: function.form,
            bound: (function.lambda.body.let_bindings())
                .map(|(binder, value)| (binder.binding, value))
                .collect(),
            unread: UnreadArguments::default(),
            followed: FxHashSet::default(),
            temporaries: Vec::new(),
        }
    }

    pub fn temporaries_of(mut self, result: &'p TypedExpr) -> Vec<&'p TypedExpr> {
        self.follow(result);
        self.temporaries
    }

    fn follow(&mut self, value: &'p TypedExpr) {
        if self.values.holds_a_borrow(value) {
            self.follow_a_borrower(value);
        } else if let Some(text) = self.values.text(value) {
            self.follow_a_text(&text);
        }
    }

    fn follow_a_borrower(&mut self, value: &'p TypedExpr) {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.follow_a_name(*binding),
            TypedExprKind::Control(control) => self.follow_each(control.results()),
            _ => self.follow_a_built_borrower(value),
        }
    }

    fn follow_a_built_borrower(&mut self, value: &'p TypedExpr) {
        match &value.kind {
            TypedExprKind::Borrow(_, lent) => self.follow_what_is_lent(lent),
            TypedExprKind::Deref(reference) => self.follow_one_borrow_path(reference),
            TypedExprKind::Call(callee, arguments) => {
                let call = PassedCall { callee, arguments };
                self.follow_returned(&self.calls.returned_by(call));
            }
            TypedExprKind::Struct(TypedStructExpr::New(_, fields)) => {
                self.follow_each(fields.iter().map(|(_, field)| field));
            }
            TypedExprKind::Variant(_, payloads, _) => self.follow_each(payloads),
            _ => {}
        }
    }

    fn follow_each(&mut self, values: impl IntoIterator<Item = &'p TypedExpr>) {
        for value in values {
            self.follow(value);
        }
    }

    fn follow_a_name(&mut self, binding: BindingId) {
        if self.followed.insert(binding) {
            self.follow_each(self.bound.get(&binding).copied());
            for argument in self.unread.take_what_is_read_by(binding) {
                self.follow_an_argument(argument);
            }
        }
    }

    fn follow_what_is_lent(&mut self, lent: &'p TypedExpr) {
        self.collect_if_dropped(lent);
        self.follow_one_borrow_path(lent);
    }

    fn collect_if_dropped(&mut self, lent: &'p TypedExpr) {
        if self.values.is_dropped_by(self.form, lent) {
            self.temporaries.push(lent);
        }
    }

    fn follow_one_borrow_path(&mut self, value: &'p TypedExpr) {
        if !self.values.holds_one_borrow_path(value) {
            return;
        }
        if self.values.holds_an_iterator(value) {
            self.follow_the_items_of(value);
        } else {
            self.follow(value);
        }
    }

    fn follow_the_items_of(&mut self, iterator: &'p TypedExpr) {
        match &iterator.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(name)) if self.followed.insert(*name) => {
                if let Some(bound) = self.bound.get(name).copied() {
                    self.follow_the_items_of(bound);
                }
            }
            TypedExprKind::Control(control) => {
                for result in control.results() {
                    self.follow_the_items_of(result);
                }
            }
            TypedExprKind::Call(callee, arguments) => {
                let call = PassedCall { callee, arguments };
                self.follow_returned(&self.calls.returned_in_items_of(call));
            }
            _ => {}
        }
    }

    fn follow_returned(&mut self, returned: &ReturnedArguments<'p>) {
        for argument in &returned.arguments {
            self.follow_an_argument(*argument);
        }
        let first_slot = self.unread.add_the_rest_of(&returned.arguments);
        for callback in &returned.callbacks {
            self.follow_a_callback(callback, first_slot);
        }
    }

    fn follow_an_argument(&mut self, argument: ReturnedArgument<'p>) {
        if let Some(lent) = argument.lent_value() {
            self.collect_if_dropped(lent);
        }
        if let Some(holder) = argument.holder_of_contents() {
            self.follow_one_borrow_path(holder);
        }
    }

    fn follow_a_callback(&mut self, callback: &ReturnedCallback<'p>, first_slot: usize) {
        if let Some(lambda) = self.called_lambda(callback.closure()) {
            (self.unread).let_parameters_read(lambda, callback.slots_by_parameter(first_slot));
            self.follow_the_result_of(lambda);
        }
    }

    fn follow_the_result_of(&mut self, closure: &'p TypedLambda) {
        let calling_form = std::mem::replace(&mut self.form, FunctionForm::Closure);
        self.follow_each(closure.body.tail());
        self.form = calling_form;
    }

    fn called_lambda(&mut self, closure: &'p TypedExpr) -> Option<&'p TypedLambda> {
        match &closure.kind {
            TypedExprKind::Fn(lambda) => Some(lambda),
            TypedExprKind::Leaf(TypedLeaf::Local(name)) if self.followed.insert(*name) => {
                self.bound.get(name)?.lambda_value()
            }
            _ => None,
        }
    }

    fn follow_a_text(&mut self, text: &EmittedValue<'p>) {
        match &text.value().kind {
            _ if !text.is_a_text() => self.follow(text.value()),
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.follow_a_name(*binding),
            TypedExprKind::Control(_) => {
                for result in text.choices() {
                    self.follow_a_text(result);
                }
            }
            _ => self.follow_chosen_texts(text.choices()),
        }
    }

    fn follow_chosen_texts(&mut self, choices: &[EmittedValue<'p>]) {
        let is_one_lent = (choices.iter()).any(|choice| choice.value().ty.is_reference());
        for choice in choices {
            let found = self.temporaries.len();
            self.follow_a_text(choice);
            let is_innermost = self.temporaries.len() == found;
            if is_one_lent && is_innermost && self.values.is_dropped(choice) {
                self.temporaries.push(choice.value());
            }
        }
    }
}
