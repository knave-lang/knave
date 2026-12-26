use rustc_hash::FxHashMap;

use super::kept_argument::{ArgumentSlot, KeptArgument};
use super::storage_place::StoragePlace;
use crate::core::BindingId;
use crate::ownership::returned::DroppedStorage;
use crate::types::{DefinitionTable, ProgramDefinitions, TypedExpr, TypedExprKind, TypedProgram};

#[derive(Default)]
pub(super) struct ArgumentPlaces {
    innermost: FxHashMap<*const TypedExpr, KeptArgument>,
    calls: FxHashMap<ArgumentSlot, usize>,
}

impl ArgumentPlaces {
    pub(super) fn in_program(program: &TypedProgram) -> Self {
        let mut places = Self::default();
        for definition in ProgramDefinitions::new(program).judged_of_user() {
            places.number_in(definition.binding, &definition.value, None);
        }
        places
    }

    pub(super) fn innermost_around(&self, expr: &TypedExpr) -> Option<KeptArgument> {
        self.innermost.get(&std::ptr::from_ref(expr)).copied()
    }

    pub(super) fn storage(&self, dropped: &DroppedStorage) -> StoragePlace {
        match dropped {
            DroppedStorage::Local(local) => StoragePlace::Local(*local),
            DroppedStorage::Temporary(value) => self.temporary(value),
        }
    }

    pub(super) fn temporary(&self, value: &TypedExpr) -> StoragePlace {
        StoragePlace::Temporary {
            argument: self.innermost_around(value),
            span: value.span,
        }
    }

    fn number_in(
        &mut self,
        definition: BindingId,
        expr: &TypedExpr,
        enclosing: Option<KeptArgument>,
    ) {
        let innermost = self.innermost_around(expr).or(enclosing);
        if let Some(argument) = innermost {
            self.innermost.insert(std::ptr::from_ref(expr), argument);
        }
        self.number_arguments(definition, expr);
        for child in expr.children() {
            self.number_in(definition, child, innermost);
        }
    }

    fn number_arguments(&mut self, definition: BindingId, expr: &TypedExpr) {
        if let TypedExprKind::Call(callee, arguments) = &expr.kind
            && let Some(function) = DefinitionTable::called_global(callee)
        {
            for (position, argument) in arguments.iter().enumerate() {
                let slot = ArgumentSlot {
                    definition,
                    function,
                    position,
                    call_span: expr.span,
                    span: argument.value.span,
                };
                self.number(slot, &argument.value);
            }
        }
    }

    fn number(&mut self, slot: ArgumentSlot, argument: &TypedExpr) {
        let calls = self.calls.entry(slot).or_default();
        let place = KeptArgument::new(slot, *calls);
        *calls += 1;
        self.innermost.insert(std::ptr::from_ref(argument), place);
    }
}
