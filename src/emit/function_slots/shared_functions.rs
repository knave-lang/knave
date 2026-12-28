use std::cell::OnceCell;

use rustc_hash::FxHashSet;

use super::function_slot_search::FunctionSlotSearch;
use super::let_pointers::LetPointers;
use super::slot_types::SlotTypes;
use super::written_types::WrittenTypes;
use super::written_value::WrittenValue;
use crate::emit::function_slots::declared_callee::DeclaredCallee;
use crate::emit::function_slots::emitted_node::EmittedNode;
use crate::emit::held_closures::HeldClosures;
use crate::emit::plan::EmitPlan;
use crate::types::{PassedCall, Type, TypedBinder, TypedDefinition, TypedExpr, TypedProgram};

struct SearchedDefinition<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
    definition: &'a TypedDefinition,
}

impl SearchedDefinition<'_> {
    fn called_values<'v>(&self, call: &PassedCall<'v>) -> Vec<&'v TypedExpr> {
        (call
            .arguments
            .iter()
            .map(|argument| &argument.value)
            .enumerate())
        .filter(|(_, value)| matches!(value.ty, Type::Function(..)))
        .filter(|(position, _)| self.only_calls(call.callee, *position))
        .map(|(_, value)| value)
        .collect()
    }

    fn only_calls(&self, callee: &TypedExpr, position: usize) -> bool {
        DeclaredCallee::of(self.program, self.plan, callee)
            .is_some_and(|declared| declared.only_calls(position))
    }

    fn written_types(&self) -> WrittenTypes {
        let found = FunctionSlotSearch::of(self.program, self.plan, self.definition);
        let sites = SlotTypes::written_for(&found.slots);
        let pointers = LetPointers::of(&found, &sites);
        WrittenTypes { sites, pointers }
    }
}

#[derive(Default)]
pub(in crate::emit) struct SharedFunctions<'a> {
    definition: Option<SearchedDefinition<'a>>,
    written: OnceCell<WrittenTypes>,
    only_called: FxHashSet<EmittedNode>,
}

impl<'a> SharedFunctions<'a> {
    pub(in crate::emit) fn of(
        program: &'a TypedProgram,
        plan: &'a EmitPlan<'a>,
        definition: &'a TypedDefinition,
    ) -> Self {
        Self {
            definition: Some(SearchedDefinition {
                program,
                plan,
                definition,
            }),
            written: OnceCell::new(),
            only_called: FxHashSet::default(),
        }
    }

    pub(in crate::emit) fn pass(&mut self, call: &PassedCall) {
        if let Some(definition) = &self.definition {
            let values = definition.called_values(call);
            (self.only_called).extend(values.into_iter().map(EmittedNode::of));
        }
    }

    pub(in crate::emit) fn annotated(&self, binder: TypedBinder) -> TypedBinder {
        let shares = binder.ty.holds_function() && self.written().sites.has_let(binder.binding);
        TypedBinder {
            annotated: binder.annotated || shares,
            ..binder
        }
    }

    pub(in crate::emit) fn pointers_in(&self, binder: &TypedBinder) -> HeldClosures {
        if binder.ty.holds_function() {
            self.written().pointers.within(binder.binding)
        } else {
            HeldClosures::None
        }
    }

    pub(in crate::emit) fn needs_type(&self, value: &TypedExpr) -> bool {
        matches!(value.ty, Type::Function(..))
            && !self.only_called.contains(&EmittedNode::of(value))
            && self.written().sites.has_value(&WrittenValue::of(value))
    }

    fn written(&self) -> &WrittenTypes {
        (self.written).get_or_init(|| {
            (self.definition.as_ref())
                .map(SearchedDefinition::written_types)
                .unwrap_or_default()
        })
    }
}
