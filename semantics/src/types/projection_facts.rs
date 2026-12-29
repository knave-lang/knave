use super::display::TypeDisplay;
use super::projection::ProjectionTable;
use super::unifier::Unifier;
use crate::core::BindingArena;

pub(super) struct ProjectionFacts<'l> {
    pub(super) bindings: &'l BindingArena,
    pub(super) projections: &'l ProjectionTable,
    pub(super) unifier: &'l Unifier,
    pub(super) display: TypeDisplay<'l>,
}
