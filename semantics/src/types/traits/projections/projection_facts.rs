use super::projection::ProjectionTable;
use crate::core::BindingArena;
use crate::types::ty::TypeDisplay;
use crate::types::unification::Unifier;

pub(in crate::types) struct ProjectionFacts<'l> {
    pub(in crate::types) bindings: &'l BindingArena,
    pub(in crate::types) projections: &'l ProjectionTable,
    pub(in crate::types) unifier: &'l Unifier,
    pub(in crate::types) display: TypeDisplay<'l>,
}
