use super::slot_search::SlotSearch;
use crate::emit::function_slots::slot_entry::TypeReach;
use crate::emit::function_slots::slot_view::SlotView;
use crate::types::{Type, TypedExpr};

pub(super) struct PartSlots<'s, S> {
    search: &'s mut S,
    result: Option<&'s Type>,
}

impl<'s, 'a, S: SlotSearch<'a>> PartSlots<'s, S> {
    pub(super) fn new(search: &'s mut S) -> Self {
        Self {
            search,
            result: None,
        }
    }

    pub(super) fn of_arguments(search: &'s mut S, result: &'s Type) -> Self {
        Self {
            search,
            result: Some(result),
        }
    }

    pub(super) fn all<'e>(
        &mut self,
        parts: impl IntoIterator<Item = (&'e TypedExpr, Type)>,
        reach: TypeReach,
    ) {
        for (value, declared) in parts {
            self.one(value, &declared, reach);
        }
    }

    pub(super) fn one(&mut self, value: &TypedExpr, declared: &Type, reach: TypeReach) {
        let fills_a_result = (self.result)
            .is_some_and(|result| result == declared || SlotView::is_filled_by_holders(result));
        let flows = self.search.flows();
        let reach = if fills_a_result {
            flows.argument_reach(declared, reach)
        } else {
            flows.part_reach(declared, reach)
        };
        let shape = self.search.expr(value, reach.value);
        self.search.flows().flow(&shape, declared, reach.entry);
    }
}
