use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::definition_order::DefinitionOrder;
use super::definition_outcomes::DefinitionOutcomes;
use super::schemes::Schemes;
use crate::core::BindingId;
use crate::types::bounds::ImpliedBounds;
use crate::types::component::ComponentTypes;
use crate::types::instantiation::{OpenScheme, UnreachedFunctions};
use crate::types::ty::Type;

#[derive(Default)]
pub(in crate::types) struct SchemeEnvironment {
    pub(in crate::types) schemes: Schemes,
    pub(in crate::types) component: ComponentTypes,
    pub(in crate::types) order: DefinitionOrder,
    pub(in crate::types) outcomes: DefinitionOutcomes,
    pub(in crate::types) implied_bounds: ImpliedBounds,
    unreached: Rc<UnreachedFunctions>,
}

impl SchemeEnvironment {
    pub(in crate::types) fn new(
        pinned: FxHashMap<BindingId, Type>,
        unreached: Rc<UnreachedFunctions>,
    ) -> Self {
        Self {
            schemes: Schemes::new(pinned),
            unreached,
            ..Self::default()
        }
    }

    pub(in crate::types) fn scheme_before_any_pin(&self, callee: BindingId) -> Option<&OpenScheme> {
        let caller = self.order.recursive_group().first()?;
        self.unreached.scheme_seen_by(*caller, callee)
    }
}
