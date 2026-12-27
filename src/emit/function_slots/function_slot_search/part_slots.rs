use super::slot_search::SlotSearch;
use crate::emit::function_slots::slot_entry::TypeReach;
use crate::types::{Type, TypedExpr};

pub(super) struct PartSlots<'s, S> {
    search: &'s mut S,
}

impl<'s, 'a, S: SlotSearch<'a>> PartSlots<'s, S> {
    pub(super) fn new(search: &'s mut S) -> Self {
        Self { search }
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
        let reach = self.search.flows().part_reach(declared, reach);
        let shape = self.search.expr(value, reach.value);
        self.search.flows().flow(&shape, declared, reach.entry);
    }
}
