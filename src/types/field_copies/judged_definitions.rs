use rustc_hash::FxHashSet;

use super::copies::FieldCopies;
use crate::core::BindingId;
use crate::types::typed::{TypedDefinition, TypedModule};

pub struct JudgedDefinitions {
    replaced: FxHashSet<BindingId>,
}

impl JudgedDefinitions {
    pub fn new(copies: &FieldCopies) -> Self {
        Self {
            replaced: copies.checked().readers(),
        }
    }

    pub fn of<'d>(
        self,
        modules: impl IntoIterator<Item = &'d TypedModule>,
    ) -> impl Iterator<Item = &'d TypedDefinition> {
        (modules.into_iter().flat_map(|module| &module.definitions))
            .filter(move |definition| !self.replaced.contains(&definition.binding))
    }
}
