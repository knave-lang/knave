use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::bounds::ImpliedBounds;
use super::component::ComponentTypes;
use super::definition_order::DefinitionOrder;
use super::definition_outcomes::DefinitionOutcomes;
use super::pinning::{OpenScheme, UnreachedFunctions};
use super::schemes::Schemes;
use super::ty::Type;
use crate::core::BindingId;

#[derive(Default)]
pub(super) struct SchemeEnvironment {
    pub(super) schemes: Schemes,
    pub(super) component: ComponentTypes,
    pub(super) order: DefinitionOrder,
    pub(super) outcomes: DefinitionOutcomes,
    pub(super) implied_bounds: ImpliedBounds,
    unreached: Rc<UnreachedFunctions>,
}

impl SchemeEnvironment {
    pub(super) fn new(
        pinned: FxHashMap<BindingId, Type>,
        unreached: Rc<UnreachedFunctions>,
    ) -> Self {
        Self {
            schemes: Schemes::new(pinned),
            unreached,
            ..Self::default()
        }
    }

    pub(super) fn scheme_before_any_pin(&self, callee: BindingId) -> Option<&OpenScheme> {
        let caller = self.order.recursive_group().first()?;
        self.unreached.scheme_seen_by(*caller, callee)
    }
}
