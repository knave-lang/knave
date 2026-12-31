use crate::core::BindingId;

pub(in crate::types) struct EnclosingScope {
    locals: Vec<BindingId>,
}

impl EnclosingScope {
    pub(in crate::types) fn of(locals: impl Iterator<Item = BindingId>) -> Self {
        Self {
            locals: locals.collect(),
        }
    }

    pub(super) fn locals(&self) -> &[BindingId] {
        &self.locals
    }
}
