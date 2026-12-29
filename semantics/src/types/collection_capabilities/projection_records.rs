use std::rc::Rc;

use crate::core::BindingId;
use crate::types::projection::ProjectionTable;
use crate::types::projections_builder::ProjectionsBuilder;

pub(in crate::types) trait ProjectionRecords {
    fn record_projection_arity(&mut self, binding: BindingId);
    fn projections(&mut self) -> ProjectionsBuilder<'_>;
    fn declared_projections(&self, trait_binding: BindingId) -> Vec<BindingId>;
    fn adopt_projections(&mut self, projections: Rc<ProjectionTable>);
}
