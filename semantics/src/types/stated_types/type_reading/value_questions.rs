use rustc_hash::FxHashMap;

use super::TypeReading;
use super::settled_calls::{LoneLiteral, SettledCalls};
use super::value_reader::ValueReader;
use crate::core::BindingId;
use crate::types::stated_types::stating_rules::StatingRules;
use crate::types::ty::Type;
use crate::types::typed::{TypedArgument, TypedExpr, TypedLambda};

pub(in crate::types::stated_types) struct ValueQuestions<'r, R> {
    reading: TypeReading<'r, R>,
    settled_calls: &'r SettledCalls,
}

impl<'r, R: StatingRules> ValueQuestions<'r, R> {
    pub(in crate::types::stated_types) fn new(
        rules: &'r R,
        settled_calls: &'r SettledCalls,
    ) -> Self {
        Self {
            settled_calls,
            reading: TypeReading {
                remembered: Some(FxHashMap::default()),
                ..TypeReading::new(rules)
            },
        }
    }

    pub(in crate::types::stated_types) fn enter_closure(&mut self, closure: &TypedLambda) {
        let stated = (self.reading.state.rules).stated_parameter_types(closure);
        self.reading.parameters(closure, stated);
    }

    pub(in crate::types::stated_types) fn states_local(&self, local: BindingId) -> bool {
        let state = &self.reading.state;
        (state.locals.get(&local)).is_some_and(|read| state.open.holes.is_filled(read))
    }

    pub(in crate::types::stated_types) fn states_every_part_of(
        &mut self,
        value: &TypedExpr,
    ) -> bool {
        let read = self.reading.read(value);
        self.reading.state.open.holes.is_filled(&read)
    }

    pub(in crate::types::stated_types) fn states_each_argument(
        &mut self,
        callee: &TypedExpr,
        arguments: &[TypedArgument],
    ) -> bool {
        let links_elsewhere = self.reading.state.open.links.set_aside();
        let passed = self.reading.read_each(arguments);
        let states_each = self.states_each_passed(callee, (arguments, &passed));
        self.reading.state.open.links.restore(links_elsewhere);
        states_each
    }

    fn states_each_passed(
        &mut self,
        callee: &TypedExpr,
        (arguments, passed): (&[TypedArgument], &[Type]),
    ) -> bool {
        let open = self.left_open(passed);
        if open.is_empty() {
            return true;
        }
        match LoneLiteral::given_to(callee, arguments, &open) {
            Some(literal) => {
                let settled_calls = self.settled_calls;
                settled_calls.state(&literal, || self.settles_each(callee, passed))
            }
            None => self.settles_each(callee, passed),
        }
    }

    fn left_open(&self, passed: &[Type]) -> Vec<usize> {
        let holes = &self.reading.state.open.holes;
        (0..passed.len())
            .filter(|position| !holes.is_filled(&passed[*position]))
            .collect()
    }

    fn settles_each(&mut self, callee: &TypedExpr, passed: &[Type]) -> bool {
        let callee = self.reading.callee(callee);
        self.reading.returned(&callee, passed.to_vec());
        let open = &mut self.reading.state.open;
        open.links.follow(&mut open.holes);
        self.left_open(passed).is_empty()
    }
}
