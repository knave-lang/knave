use super::bounds::DeclaredGenericBounds;
use super::display::TypeDisplay;
use super::projection::ProjectionTable;
use crate::core::BindingArena;

pub(super) struct ProjectionFacts<'l> {
    pub(super) bindings: &'l BindingArena,
    pub(super) projections: &'l ProjectionTable,
    pub(super) declared: DeclaredGenericBounds<'l>,
    pub(super) display: TypeDisplay<'l>,
}
