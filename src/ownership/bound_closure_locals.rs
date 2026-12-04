use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::definitions::LocalDefinitions;
use crate::core::BindingId;
use crate::types::TypedLambda;

#[derive(Default)]
pub(super) struct BoundClosureLocals {
    innermost: Option<Rc<FxHashSet<BindingId>>>,
}

impl BoundClosureLocals {
    pub(super) fn enter(&mut self, lambda: &TypedLambda) -> Self {
        let own = LocalDefinitions::default().of(lambda);
        std::mem::replace(
            self,
            Self {
                innermost: Some(own),
            },
        )
    }

    pub(super) fn owns(&self, local: BindingId) -> bool {
        (self.innermost.as_ref()).is_none_or(|own| own.contains(&local))
    }
}
