use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::TypedBinder;

pub struct MutableBindings<'l> {
    locals: &'l FxHashSet<BindingId>,
}

impl<'l> MutableBindings<'l> {
    pub(super) fn new(locals: &'l FxHashSet<BindingId>) -> Self {
        Self { locals }
    }

    pub fn contain(&self, local: BindingId) -> bool {
        self.locals.contains(&local)
    }

    pub fn hold_the_value_of(&self, binder: &TypedBinder) -> bool {
        self.contain(binder.binding)
            && (!binder.ty.is_reference() || binder.ty.referent().is_held_as_view())
    }
}
