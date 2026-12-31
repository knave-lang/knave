use std::rc::Rc;

use super::lowered_associated_value::LoweredAssociatedValue;
use super::projection::{AssociatedType, ProjectionTable};
use crate::core::BindingId;
use crate::types::obligations::Implementor;
use crate::types::traits::TraitTable;

pub(in crate::types) struct ProjectionsBuilder<'a> {
    table: &'a mut TraitTable,
}

impl<'a> ProjectionsBuilder<'a> {
    pub(in crate::types) fn new(table: &'a mut TraitTable) -> Self {
        Self { table }
    }

    pub(in crate::types) fn declare(self, binding: BindingId, associated: AssociatedType) {
        self.table.projections_mut().declare(binding, associated);
    }

    pub(in crate::types) fn add_rules(
        self,
        implementor: &Implementor,
        values: Vec<LoweredAssociatedValue>,
    ) {
        let projections = self.table.projections_mut();
        for value in values {
            projections.add_rule(value.projection, implementor, value.value);
        }
    }

    pub(in crate::types) fn share(self) -> Rc<ProjectionTable> {
        self.table.share_projections()
    }
}
