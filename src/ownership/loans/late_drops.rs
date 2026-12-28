use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::owners::PlainDrop;
use crate::types::{Type, TypedBinder};

pub struct LateDrops<'p> {
    plain: &'p PlainDrop<'p>,
    locals: FxHashSet<BindingId>,
}

impl<'p> LateDrops<'p> {
    pub fn among(binders: &[&TypedBinder], plain: &'p PlainDrop<'p>) -> Self {
        let locals = (binders.iter())
            .filter(|binder| !plain.is_plain(&binder.ty))
            .map(|binder| binder.binding)
            .collect();
        Self { plain, locals }
    }

    pub fn use_loans_of(&self, local: BindingId) -> bool {
        self.locals.contains(&local)
    }

    pub fn use_loans_in_a(&self, ty: &Type) -> bool {
        !self.plain.is_plain(ty)
    }
}
