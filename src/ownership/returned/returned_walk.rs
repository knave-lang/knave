use rustc_hash::{FxHashMap, FxHashSet};

use super::generic_flow::GenericFlow;
use super::returned_calls::ReturnedCalls;
use super::returned_values::ReturnedValues;
use super::returning_function::{FunctionForm, ReturningFunction};
use crate::core::BindingId;
use crate::types::{
    Borrow, PassedCall, TemplateTies, TypedArgument, TypedExpr, TypedExprKind, TypedLambda,
    TypedLeaf, TypedStructExpr,
};

pub struct ReturnedWalk<'w, 'p> {
    calls: &'w ReturnedCalls<'p>,
    values: &'w ReturnedValues<'p>,
    form: FunctionForm,
    bound: FxHashMap<BindingId, &'p TypedExpr>,
    sources: FxHashMap<BindingId, Vec<&'p TypedArgument>>,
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
            sources: FxHashMap::default(),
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
        } else if self.values.may_return_a_borrow(value) {
            self.follow_a_text(value);
        }
    }

    fn follow_a_borrower(&mut self, value: &'p TypedExpr) {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.follow_a_name(*binding),
            TypedExprKind::Borrow(_, lent) => self.follow_what_is_lent(lent),
            TypedExprKind::Deref(reference) => self.follow_one_borrow_path(reference),
            TypedExprKind::Call(callee, arguments) => {
                self.follow_a_call(PassedCall { callee, arguments });
            }
            TypedExprKind::Struct(TypedStructExpr::New(_, fields)) => {
                self.follow_each(fields.iter().map(|(_, field)| field));
            }
            TypedExprKind::Variant(_, payloads, _) => self.follow_each(payloads),
            TypedExprKind::Control(control) => self.follow_each(control.results()),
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
            for source in self.sources.remove(&binding).unwrap_or_default() {
                self.follow_an_argument(source);
            }
        }
    }

    fn follow_what_is_lent(&mut self, lent: &'p TypedExpr) {
        if self.values.is_dropped(lent) || self.is_refused_by_its_type(lent) {
            self.temporaries.push(lent);
        }
        self.follow_one_borrow_path(lent);
    }

    fn is_refused_by_its_type(&self, lent: &TypedExpr) -> bool {
        self.form == FunctionForm::OneTypeDefinition && self.values.is_typed_as_created(lent)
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
                self.follow_arguments(call, self.calls.item_ties(call));
            }
            _ => {}
        }
    }

    fn follow_a_call(&mut self, call: PassedCall<'p>) {
        self.follow_arguments(call, self.calls.ties(call));
        self.follow_a_closure(call.callee, call.arguments.iter().map(|only| vec![only]));
    }

    fn follow_arguments(&mut self, call: PassedCall<'p>, ties: Option<TemplateTies>) {
        if let Some(ties) = ties {
            self.follow_tied_arguments(call, &ties);
        }
        if let Some(flow) = self.calls.flow(call.callee) {
            self.follow_generic_arguments(call, &flow);
        }
    }

    fn follow_tied_arguments(&mut self, call: PassedCall<'p>, ties: &TemplateTies) {
        for (position, argument) in call.arguments.iter().enumerate() {
            if ties.tie_at(position).is_some() {
                self.follow_an_argument(argument);
                self.follow_a_callback_of_known_type(call, position);
            }
        }
    }

    fn follow_an_argument(&mut self, argument: &'p TypedArgument) {
        match argument.borrow {
            Borrow::Shared => self.follow_what_is_lent(&argument.value),
            _ => self.follow_one_borrow_path(&argument.value),
        }
    }

    fn follow_a_callback_of_known_type(&mut self, call: PassedCall<'p>, position: usize) {
        let flow = self.calls.flow(call.callee);
        if flow.is_some_and(|flow| flow.returns_a_known_type_from(position)) {
            self.follow_a_closure(&call.arguments[position].value, std::iter::empty());
        }
    }

    fn follow_generic_arguments(&mut self, call: PassedCall<'p>, flow: &GenericFlow<'p>) {
        for (position, argument) in call.arguments.iter().enumerate() {
            if flow.gives_back_a_borrow_at(position, &call.callee.ty) {
                self.follow_one_borrow_path(&argument.value);
            }
            if flow.gives_back_what_is_returned_by(position, &call.callee.ty) {
                self.follow_a_callback(call, flow, position);
            }
        }
    }

    fn follow_a_callback(&mut self, call: PassedCall<'p>, flow: &GenericFlow<'p>, position: usize) {
        let sources = (flow
            .positions_read_by(position, &call.callee.ty)
            .into_iter())
        .map(|positions| {
            positions
                .into_iter()
                .map(|source| &call.arguments[source])
                .collect()
        });
        self.follow_a_closure(&call.arguments[position].value, sources);
    }

    fn follow_a_closure(
        &mut self,
        closure: &'p TypedExpr,
        sources: impl Iterator<Item = Vec<&'p TypedArgument>>,
    ) {
        let Some(lambda) = self.called_lambda(closure) else {
            return;
        };
        for (parameter, sources) in lambda.params.iter().zip(sources) {
            self.sources.insert(parameter.binding, sources);
        }
        let calling_form = std::mem::replace(&mut self.form, FunctionForm::Closure);
        self.follow_each(lambda.body.tail());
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

    fn follow_a_text(&mut self, text: &'p TypedExpr) {
        match &text.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.follow_a_name(*binding),
            TypedExprKind::Control(control) => self.follow_each(control.results()),
            TypedExprKind::Call(callee, arguments) => self.follow_chosen_texts(
                &self
                    .calls
                    .given_back_whole(PassedCall { callee, arguments }),
            ),
            _ => {}
        }
    }

    fn follow_chosen_texts(&mut self, choices: &[&'p TypedExpr]) {
        let is_one_lent = choices.iter().any(|choice| choice.ty.is_reference());
        for choice in choices {
            let found = self.temporaries.len();
            self.follow(choice);
            let is_innermost = self.temporaries.len() == found;
            if is_one_lent && is_innermost && self.values.is_dropped(choice) {
                self.temporaries.push(choice);
            }
        }
    }
}
