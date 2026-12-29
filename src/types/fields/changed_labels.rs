use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::changed_field::ChangedField;
use crate::core::{FieldLabel, WritingModule};
use crate::source::Span;
use crate::types::ty::GenericId;
use crate::types::typed::TypedExpr;

#[derive(PartialEq, Eq, Hash)]
struct LabelOfParameter {
    owner: GenericId,
    name: Rc<str>,
    span: Span,
    written_in: WritingModule,
}

#[derive(Default)]
pub(in crate::types) struct ChangedLabels {
    written: FxHashSet<LabelOfParameter>,
}

impl LabelOfParameter {
    fn new(owner: GenericId, label: &FieldLabel) -> Self {
        Self {
            owner,
            name: Rc::clone(&label.name),
            span: label.span,
            written_in: label.written_in,
        }
    }
}

impl ChangedLabels {
    pub(in crate::types) fn within(expr: &TypedExpr) -> Self {
        let mut labels = Self::default();
        labels.add_from(expr);
        labels
    }

    pub(in crate::types) fn contain(&self, owner: GenericId, label: &FieldLabel) -> bool {
        (self.written).contains(&LabelOfParameter::new(owner, label))
    }

    fn add_from(&mut self, expr: &TypedExpr) {
        let changed = ChangedField::all_changed_by(expr);
        (self.written).extend(changed.iter().filter_map(|field| {
            let owner = field.owner_parameter()?;
            Some(LabelOfParameter::new(owner, field.label))
        }));
        for child in expr.children() {
            self.add_from(child);
        }
    }
}
