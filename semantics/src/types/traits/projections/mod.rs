mod associated;
mod lowered_associated_value;
mod open_type;
mod projection;
mod projection_check;
mod projection_facts;
mod projections_builder;
mod written_projection;

pub(in crate::types) use associated::AssociatedValueCheck;
pub(in crate::types) use lowered_associated_value::LoweredAssociatedValue;
pub(super) use open_type::OpenType;
pub use projection::{AssociatedType, ProjectionTable};
pub(in crate::types) use projection_check::ProjectionCheck;
pub(in crate::types) use projection_facts::ProjectionFacts;
pub(in crate::types) use projections_builder::ProjectionsBuilder;
pub(in crate::types) use written_projection::WrittenProjection;
