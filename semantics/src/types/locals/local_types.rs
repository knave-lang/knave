use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::ty::Type;

#[derive(Default)]
pub(in crate::types) struct LocalTypes {
    types: FxHashMap<BindingId, Type>,
}

impl LocalTypes {
    pub(super) fn bind(&mut self, local: BindingId, ty: Type) {
        self.types.insert(local, ty);
    }

    pub(in crate::types) fn of(&self, local: BindingId) -> &Type {
        &self.types[&local]
    }

    pub(in crate::types) fn bound(&self) -> impl Iterator<Item = BindingId> {
        self.types.keys().copied()
    }
}
