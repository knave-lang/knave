use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::changed_field::ChangedField;
use crate::core::FieldLabel;
use crate::source::Span;
use crate::types::typed::TypedExpr;

#[derive(Default)]
pub(in crate::types) struct ChangedLabels {
    written: FxHashSet<(Span, Rc<str>)>,
}

impl ChangedLabels {
    pub(in crate::types) fn within(expr: &TypedExpr) -> Self {
        let mut labels = Self::default();
        labels.add_from(expr);
        labels
    }

    pub(in crate::types) fn contain(&self, label: &FieldLabel) -> bool {
        self.written.contains(&Self::key(label))
    }

    fn add_from(&mut self, expr: &TypedExpr) {
        let changed = ChangedField::all_changed_by(expr);
        self.written
            .extend(changed.iter().map(|field| Self::key(field.label)));
        for child in expr.children() {
            self.add_from(child);
        }
    }

    fn key(label: &FieldLabel) -> (Span, Rc<str>) {
        (label.span, Rc::clone(&label.name))
    }
}
