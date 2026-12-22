use std::cell::OnceCell;

use super::function_slot_search::FunctionSlotSearch;
use super::plan::EmitPlan;
use super::slot_types::SlotTypes;
use super::written_sites::WrittenSites;
use super::written_value::WrittenValue;
use crate::types::{Type, TypedBinder, TypedExpr, TypedProgram};

struct SearchedDefinition<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
    value: &'a TypedExpr,
}

impl SearchedDefinition<'_> {
    fn written_sites(&self) -> WrittenSites {
        let slots = FunctionSlotSearch::of(self.program, self.plan, self.value);
        SlotTypes::written_for(&slots)
    }
}

#[derive(Default)]
pub(super) struct SharedFunctions<'a> {
    definition: Option<SearchedDefinition<'a>>,
    written: OnceCell<WrittenSites>,
}

impl<'a> SharedFunctions<'a> {
    pub(super) fn of(
        program: &'a TypedProgram,
        plan: &'a EmitPlan<'a>,
        value: &'a TypedExpr,
    ) -> Self {
        Self {
            definition: Some(SearchedDefinition {
                program,
                plan,
                value,
            }),
            written: OnceCell::new(),
        }
    }

    pub(super) fn annotated(&self, binder: TypedBinder) -> TypedBinder {
        let shares = binder.ty.holds_function() && self.written().has_let(binder.binding);
        TypedBinder {
            annotated: binder.annotated || shares,
            ..binder
        }
    }

    pub(super) fn needs_type(&self, value: &TypedExpr) -> bool {
        matches!(value.ty, Type::Function(..)) && self.written().has_value(&WrittenValue::of(value))
    }

    fn written(&self) -> &WrittenSites {
        (self.written).get_or_init(|| {
            (self.definition.as_ref())
                .map(SearchedDefinition::written_sites)
                .unwrap_or_default()
        })
    }
}
