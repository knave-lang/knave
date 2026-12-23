use rustc_hash::FxHashMap;

use super::bounds::ImpliedBounds;
use super::component_types::ComponentTypes;
use super::definition_order::DefinitionOrder;
use super::definition_outcomes::DefinitionOutcomes;
use super::open_literals::OpenSchemes;
use super::schemes::Schemes;
use super::ty::Type;
use crate::core::BindingId;

#[derive(Default)]
pub(super) struct SchemeEnvironment {
    pub(super) schemes: Schemes,
    pub(super) open_schemes: OpenSchemes,
    pub(super) component: ComponentTypes,
    pub(super) order: DefinitionOrder,
    pub(super) outcomes: DefinitionOutcomes,
    pub(super) implied_bounds: ImpliedBounds,
}

impl SchemeEnvironment {
    pub(super) fn new(pinned: FxHashMap<BindingId, Type>, open_schemes: OpenSchemes) -> Self {
        Self {
            schemes: Schemes::new(pinned),
            open_schemes,
            ..Self::default()
        }
    }
}
