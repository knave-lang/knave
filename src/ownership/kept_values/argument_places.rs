use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::source::Span;
use crate::types::{
    DefinitionTable, ProgramDefinitions, TypedDefinition, TypedExpr, TypedExprKind, TypedProgram,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct KeptArgument {
    slot: ArgumentSlot,
    calls_before: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct ArgumentSlot {
    definition: BindingId,
    function: BindingId,
    position: usize,
    span: Span,
}

#[derive(Default)]
pub(super) struct ArgumentPlaces {
    places: FxHashMap<*const TypedExpr, KeptArgument>,
    calls: FxHashMap<ArgumentSlot, usize>,
}

impl ArgumentPlaces {
    pub(super) fn in_program(program: &TypedProgram) -> Self {
        let mut places = Self::default();
        for definition in ProgramDefinitions::new(program).judged_of_user() {
            places.number_in(definition, &definition.value);
        }
        places
    }

    pub(super) fn of(&self, argument: &TypedExpr) -> Option<KeptArgument> {
        self.places.get(&std::ptr::from_ref(argument)).copied()
    }

    fn number_in(&mut self, definition: &TypedDefinition, expr: &TypedExpr) {
        if let TypedExprKind::Call(callee, arguments) = &expr.kind
            && let Some(function) = DefinitionTable::called_global(callee)
        {
            for (position, argument) in arguments.iter().enumerate() {
                let slot = ArgumentSlot {
                    definition: definition.binding,
                    function,
                    position,
                    span: argument.value.span,
                };
                self.number(slot, &argument.value);
            }
        }
        for child in expr.children() {
            self.number_in(definition, child);
        }
    }

    fn number(&mut self, slot: ArgumentSlot, argument: &TypedExpr) {
        let calls = self.calls.entry(slot).or_default();
        let place = KeptArgument {
            slot,
            calls_before: *calls,
        };
        *calls += 1;
        self.places.insert(std::ptr::from_ref(argument), place);
    }
}

#[cfg(test)]
impl KeptArgument {
    pub(super) fn of_call(calls_before: usize) -> Self {
        let slot = ArgumentSlot {
            definition: BindingId::from_index(0),
            function: BindingId::from_index(1),
            position: 0,
            span: Span::new(crate::source::SourceId::new(0), 0..1),
        };
        Self { slot, calls_before }
    }
}
