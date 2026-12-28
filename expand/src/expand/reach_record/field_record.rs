use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::core::Keyword;
use crate::expand::budget_arena::BudgetId;
use crate::reader::Form;

#[derive(Default)]
pub(super) struct FieldRecord {
    fields: FxHashMap<Rc<str>, FieldSites>,
}

#[derive(Default)]
struct FieldSites {
    declarers: Vec<BudgetId>,
    readers: Vec<BudgetId>,
}

impl FieldRecord {
    pub(super) fn declare(&mut self, structure: &Form, declarer: BudgetId) {
        for field in structure.as_list().into_iter().flatten() {
            if let Some(name) = Self::declared_name(field) {
                let sites = self.fields.entry(name).or_default();
                sites.declarers.push(declarer);
            }
        }
    }

    pub(super) fn read(&mut self, name: &Rc<str>, reader: BudgetId) {
        let sites = self.fields.entry(Rc::clone(name)).or_default();
        sites.readers.push(reader);
    }

    pub(super) fn reads_of_one_declarer(&self) -> impl Iterator<Item = (BudgetId, BudgetId)> {
        self.fields.values().flat_map(|sites| {
            let declarer = match sites.declarers.as_slice() {
                [only] => Some(*only),
                _ => None,
            };
            let readers = sites.readers.iter();
            readers.filter_map(move |reader| Some((*reader, declarer?)))
        })
    }

    fn declared_name(field: &Form) -> Option<Rc<str>> {
        let name = field.as_list()?.first()?.as_symbol()?.name();
        Some(Keyword::field_name(name).unwrap_or(name).into())
    }
}
