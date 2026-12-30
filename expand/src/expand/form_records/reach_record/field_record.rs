use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::BudgetLink;
use crate::core::Keyword;
use crate::expand::budget_arena::BudgetId;
use crate::reader::Form;

#[derive(Default)]
pub(super) struct FieldRecord {
    fields: FxHashMap<Rc<str>, FieldSites>,
    incomplete: Vec<BudgetId>,
}

#[derive(Default)]
struct FieldSites {
    declarers: Vec<BudgetId>,
    readers: Vec<BudgetId>,
}

impl FieldSites {
    fn add_declarer(&mut self, declarer: BudgetId) {
        if !self.declarers.contains(&declarer) {
            self.declarers.push(declarer);
        }
    }

    fn links(&self) -> Vec<BudgetLink> {
        match self.declarers.as_slice() {
            [only] => BudgetLink::from_each(&self.readers, *only),
            _ => Vec::new(),
        }
    }
}

impl FieldRecord {
    pub(super) fn declare(&mut self, structure: &Form, declarer: BudgetId) {
        for field in structure.as_list().into_iter().flatten() {
            if let Some(name) = Self::declared_name(field) {
                self.declare_name(&name, declarer);
            }
        }
    }

    pub(super) fn declare_at_least(&mut self, names: &[Rc<str>], declarer: BudgetId) {
        self.incomplete.push(declarer);
        for name in names {
            self.declare_name(name, declarer);
        }
    }

    fn declare_name(&mut self, name: &Rc<str>, declarer: BudgetId) {
        let sites = self.fields.entry(Rc::clone(name)).or_default();
        sites.add_declarer(declarer);
    }

    pub(super) fn read(&mut self, name: &Rc<str>, reader: BudgetId) {
        let sites = self.fields.entry(Rc::clone(name)).or_default();
        sites.readers.push(reader);
    }

    pub(super) fn links(&self) -> impl Iterator<Item = BudgetLink> {
        self.fields.values().flat_map(FieldSites::links)
    }

    pub(super) fn links_of_undeclared_reads(&self, importers: &[BudgetId]) -> Vec<BudgetLink> {
        let givers = self.incomplete.iter().chain(importers);
        let links = givers.flat_map(|giver| {
            let readers = self.undeclared_reads();
            readers.map(|user| BudgetLink {
                user,
                giver: *giver,
            })
        });
        links.collect()
    }

    fn undeclared_reads(&self) -> impl Iterator<Item = BudgetId> {
        let undeclared = (self.fields.values()).filter(|sites| sites.declarers.is_empty());
        undeclared.flat_map(|sites| sites.readers.iter().copied())
    }

    fn declared_name(field: &Form) -> Option<Rc<str>> {
        let name = field.as_list()?.first()?.as_symbol()?.name();
        Some(Keyword::field_name(name).unwrap_or(name).into())
    }
}
