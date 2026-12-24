use std::cell::OnceCell;

use crate::core::BindingId;
use crate::types::TypedExpr;
use crate::types::owners::{ChangingClosures, LaterUses, LocalUses};

pub struct LocalFacts<'p> {
    definition: &'p TypedExpr,
    uses: OnceCell<LocalUses>,
    later_uses: OnceCell<LaterUses>,
    changing_closures: OnceCell<ChangingClosures>,
}

impl<'p> LocalFacts<'p> {
    pub fn new(definition: &'p TypedExpr) -> Self {
        Self {
            definition,
            uses: OnceCell::new(),
            later_uses: OnceCell::new(),
            changing_closures: OnceCell::new(),
        }
    }

    pub fn is_used(&self, local: BindingId) -> bool {
        (self.uses)
            .get_or_init(|| LocalUses::of(self.definition))
            .uses(local)
    }

    pub fn is_used_after(&self, local: BindingId, code: &TypedExpr) -> bool {
        (self.later_uses)
            .get_or_init(|| LaterUses::of(self.definition))
            .is_used_after(local, code)
    }

    pub fn may_be_a_changing_closure(&self, local: BindingId) -> bool {
        (self.changing_closures)
            .get_or_init(|| ChangingClosures::of(self.definition))
            .may_be(local)
    }
}
