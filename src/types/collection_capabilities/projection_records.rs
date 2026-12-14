use std::rc::Rc;

use crate::core::BindingId;
use crate::types::projection::ProjectionTable;
use crate::types::projections_builder::ProjectionsBuilder;
use crate::types::traits::TraitTable;

pub(in crate::types) trait ProjectionRecords {
    fn record_projection_arity(&mut self, binding: BindingId);
    fn projections(&mut self) -> ProjectionsBuilder<'_>;
    fn trait_table(&self) -> &TraitTable;
    fn adopt_projections(&mut self, projections: Rc<ProjectionTable>);
}
