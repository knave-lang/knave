use std::rc::Rc;

use super::ty::Type;
use crate::core::RustTemplate;

#[derive(Default)]
pub struct TextViews {
    rows: Vec<TextViewRow>,
}

pub(super) struct TextViewRow {
    pub(super) lent: Type,
    pub(super) template: Rc<RustTemplate>,
}

impl TextViews {
    pub(super) fn add(&mut self, row: TextViewRow) {
        self.rows.push(row);
    }

    pub(super) fn template_viewing(&self, lent: &Type) -> Option<&Rc<RustTemplate>> {
        let lent = lent.without_written_lifetimes();
        self.rows
            .iter()
            .find(|row| row.lent == lent)
            .map(|row| &row.template)
    }
}
