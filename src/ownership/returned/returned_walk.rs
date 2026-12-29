use rustc_hash::FxHashSet;

use super::bound_values::BoundValues;
use super::emitted_value::EmittedValue;
use super::named_functions::NamedFunctions;
use super::returned_argument::ReturnedArgument;
use super::returned_arguments::ReturnedArguments;
use super::returned_callback::ReturnedCallback;
use super::returned_calls::ReturnedCalls;
use super::returned_values::ReturnedValues;
use super::returning_function::ReturningFunction;
use super::unread_arguments::UnreadArguments;
use crate::core::BindingId;
use crate::types::{PassedCall, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedStructExpr};

pub struct ReturnedWalk<'w, 'p> {
    function: ReturningFunction<'p>,
    calls: &'w ReturnedCalls<'p>,
    values: &'w ReturnedValues<'p>,
    named: NamedFunctions<'w, 'p>,
    bound: BoundValues<'p>,
    unread: UnreadArguments<'p>,
    names_followed_as_values: FxHashSet<BindingId>,
    names_followed_for_items: FxHashSet<BindingId>,
    followed_bodies: FxHashSet<*const TypedLambda>,
    temporaries: Vec<&'p TypedExpr>,
}

impl<'w, 'p> ReturnedWalk<'w, 'p> {
    pub fn of(
        function: ReturningFunction<'p>,
        calls: &'w ReturnedCalls<'p>,
        values: &'w ReturnedValues<'p>,
    ) -> Self {
        Self {
            function,
            calls,
            values,
            named: NamedFunctions::new(calls, values),
            bound: BoundValues::within(function.lambda()),
            unread: UnreadArguments::default(),
            names_followed_as_values: FxHashSet::default(),
            names_followed_for_items: FxHashSet::default(),
            followed_bodies: FxHashSet::default(),
            temporaries: Vec::new(),
        }
    }

    pub fn temporaries(mut self) -> Vec<&'p TypedExpr> {
        self.follow_each(self.function.result());
        self.temporaries
    }

    fn follow(&mut self, value: &'p TypedExpr) {
        if self.values.holds_a_borrow(&value.ty) {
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
        if self.names_followed_as_values.insert(binding) {
            self.follow_each(self.bound.value_of(binding));
            let read = self.unread.take_what_is_read_by(binding);
            self.follow_arguments(read);
        }
    }

    fn follow_what_is_lent(&mut self, lent: &'p TypedExpr) {
        self.collect_if_dropped(lent);
        self.follow_one_borrow_path(lent);
    }

    fn collect_if_dropped(&mut self, lent: &'p TypedExpr) {
        if self.values.dangle_from(lent) {
            self.temporaries.push(lent);
        }
    }

    fn follow_one_borrow_path(&mut self, value: &'p TypedExpr) {
        if !self.values.holds_one_borrow_path(&value.ty) {
            return;
        }
        if self.values.holds_an_iterator(&value.ty) {
            self.follow_the_items_of(value);
        } else {
            self.follow(value);
        }
    }

    fn follow_the_items_of(&mut self, iterator: &'p TypedExpr) {
        match &iterator.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(name))
                if self.names_followed_for_items.insert(*name) =>
            {
                if let Some(bound) = self.bound.value_of(*name) {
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
        self.follow_arguments(returned.arguments.iter().copied());
        let first_slot = self.unread.add_the_rest_of(&returned.arguments);
        for callback in &returned.callbacks {
            self.follow_a_callback(callback, first_slot);
        }
    }

    fn follow_arguments(&mut self, arguments: impl IntoIterator<Item = ReturnedArgument<'p>>) {
        for argument in arguments {
            self.follow_an_argument(argument);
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
        let Some(function) = self.bound.function_of(callback.closure()) else {
            return;
        };
        let slots = callback.slots_by_parameter(first_slot);
        match function.lambda_value() {
            Some(lambda) => self.follow_a_lambda(lambda, slots),
            None => {
                let returned = (self.unread).take(self.named.slots_returned_by(function, slots));
                self.follow_arguments(returned);
            }
        }
    }

    fn follow_a_lambda(&mut self, lambda: &'p TypedLambda, slots: Vec<Vec<usize>>) {
        self.unread.let_parameters_read(lambda, slots);
        let read = (self.unread)
            .take_what_followed_parameters_read(lambda, &self.names_followed_as_values);
        self.follow_arguments(read);
        if self.followed_bodies.insert(lambda) {
            self.follow_each(lambda.body.tail());
        }
    }

    fn follow_a_text(&mut self, text: &EmittedValue<'p>) {
        match &text.value().kind {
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
