use std::cell::OnceCell;

use rustc_hash::FxHashSet;

use super::function_slot_search::FunctionSlotSearch;
use super::slot_types::SlotTypes;
use super::written_sites::WrittenSites;
use super::written_value::WrittenValue;
use crate::emit::declared_callee::DeclaredCallee;
use crate::emit::emitted_node::EmittedNode;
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

    fn written_sites(&self) -> WrittenSites {
        let slots = FunctionSlotSearch::of(self.program, self.plan, self.definition);
        SlotTypes::written_for(&slots)
    }
}

#[derive(Default)]
pub(in crate::emit) struct SharedFunctions<'a> {
    definition: Option<SearchedDefinition<'a>>,
    written: OnceCell<WrittenSites>,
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
        let shares = binder.ty.holds_function() && self.written().has_let(binder.binding);
        TypedBinder {
            annotated: binder.annotated || shares,
            ..binder
        }
    }

    pub(in crate::emit) fn needs_type(&self, value: &TypedExpr) -> bool {
        matches!(value.ty, Type::Function(..))
            && !self.only_called.contains(&EmittedNode::of(value))
            && self.written().has_value(&WrittenValue::of(value))
    }

    fn written(&self) -> &WrittenSites {
        (self.written).get_or_init(|| {
            (self.definition.as_ref())
                .map(SearchedDefinition::written_sites)
                .unwrap_or_default()
        })
    }
}
