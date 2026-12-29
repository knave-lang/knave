use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::TypedDefinition;
use crate::types::impls::{ImplAbsorption, ImplPosition};

pub(in crate::types) trait DefinitionContext {
    fn reported_count(&self) -> usize;

    fn absorb_impls(
        &mut self,
        impls: &[ImplPosition],
        definitions: &FxHashMap<BindingId, TypedDefinition>,
        absorption: &mut ImplAbsorption,
    );
}
