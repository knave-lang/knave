use super::slot_search::SlotSearch;
use crate::emit::slot_entry::TypeReach;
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
        let is_begun = self.search.flows().is_begun(declared);
        let reach = match reach {
            TypeReach::Open | TypeReach::Let(_) if is_begun => TypeReach::AfterSibling,
            _ => reach,
        };
        let shape = self.search.expr(value, reach);
        self.search.flows().flow(&shape, declared, reach);
    }
}
