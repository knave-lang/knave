use rustc_hash::FxHashMap;

use super::TypeReading;
use super::value_reader::ValueReader;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::stated_types::stating_rules::StatingRules;
use crate::types::typed::{TypedArgument, TypedExpr, TypedLambda};

pub(in crate::types::stated_types) struct ValueQuestions<'r, R> {
    reading: TypeReading<'r, R>,
}

impl<'r, R: StatingRules> ValueQuestions<'r, R> {
    pub(in crate::types::stated_types) fn in_function(rules: &'r R, function: Span) -> Self {
        Self {
            reading: TypeReading {
                remembered: Some(FxHashMap::default()),
                ..TypeReading::new(rules, function)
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
        let callee = self.reading.callee(callee);
        let passed = self.reading.read_each(arguments);
        self.reading.returned(&callee, passed.clone());
        self.reading
            .state
            .open
            .links
            .follow(&mut self.reading.state.open.holes);
        self.reading.state.open.links.restore(links_elsewhere);
        (passed.iter()).all(|passed| self.reading.state.open.holes.is_filled(passed))
    }
}
