use super::text_view_row::TextViewRow;
use crate::types::ty::{Bound, Type};

#[derive(Clone, Copy)]
pub struct GenericTextViews<'v> {
    rows: &'v [TextViewRow],
}

impl<'v> GenericTextViews<'v> {
    pub(super) fn new(rows: &'v [TextViewRow]) -> Self {
        Self { rows }
    }

    pub fn rows(self) -> impl Iterator<Item = &'v TextViewRow> {
        self.rows.iter().filter(|row| !row.params.is_empty())
    }

    pub fn viewing_reference_to(self, text: &Type, lent: &Type) -> Option<TextViewRow> {
        let lent = lent.without_written_lifetimes();
        (self.rows())
            .map(|row| row.over(text))
            .find(|row| row.lent == lent)
    }

    pub fn bounds(self) -> Option<&'v [Bound]> {
        (self.rows().find_map(|row| row.params.first())).map(|param| param.bounds.as_slice())
    }
}
