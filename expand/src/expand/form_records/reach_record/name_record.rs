use std::rc::Rc;

use super::BudgetLink;
use super::case_record::CaseRecord;
use super::failure_record::FailureRecord;
use super::field_record::FieldRecord;
use super::given_names::{GivenFields, GivenNames};
use crate::expand::budget_arena::BudgetId;
use crate::reader::Form;

#[derive(Default)]
pub(super) struct NameRecord {
    fields: FieldRecord,
    cases: CaseRecord,
    failures: FailureRecord,
}

impl NameRecord {
    pub(super) fn declare_fields(&mut self, structure: &Form, declarer: BudgetId) {
        self.fields.declare(structure, declarer);
    }

    pub(super) fn give(&mut self, names: GivenNames, giver: BudgetId) {
        if let GivenFields::AtLeast(fields) = names.fields {
            self.fields.declare_at_least(&fields, giver);
        }
        for case in &names.cases {
            self.cases.give(case, giver);
        }
        self.failures.write(giver, names.written);
    }

    pub(super) fn cases_mut(&mut self) -> &mut CaseRecord {
        &mut self.cases
    }

    pub(super) fn read_field(&mut self, name: &Rc<str>, reader: BudgetId) {
        self.fields.read(name, reader);
    }

    pub(super) fn seek(&mut self, name: &str, user: BudgetId) {
        self.failures.seek(name, user);
    }

    pub(super) fn cases(&self) -> &CaseRecord {
        &self.cases
    }

    pub(super) fn links(&self) -> Vec<BudgetLink> {
        let importers = self.cases.importers();
        (self.fields.links())
            .chain(self.fields.links_of_undeclared_reads(importers))
            .chain(self.cases.links())
            .chain(self.failures.links())
            .collect()
    }
}
