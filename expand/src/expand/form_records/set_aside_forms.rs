use rustc_hash::FxHashSet;

use crate::reader::Form;
use crate::source::Span;

#[derive(Default)]
pub(in crate::expand) struct SetAsideForms {
    spans: FxHashSet<Span>,
}

impl SetAsideForms {
    pub(in crate::expand) fn new(spans: &[Span]) -> Self {
        Self {
            spans: spans.iter().copied().collect(),
        }
    }

    pub(in crate::expand) fn taken_from(&self, forms: Vec<Form>) -> Vec<Form> {
        if self.spans.is_empty() {
            return forms;
        }
        forms
            .into_iter()
            .filter(|form| !self.spans.contains(&form.span()))
            .collect()
    }
}
