use crate::core::BindingId;
use crate::types::TypedExpr;

pub struct ReachedValue<'e> {
    value: &'e TypedExpr,
    owner: Option<BindingId>,
    locals_outward: Vec<BindingId>,
    views: Vec<&'e TypedExpr>,
}

impl<'e> ReachedValue<'e> {
    pub fn of(value: &'e TypedExpr) -> Self {
        Self {
            value,
            owner: value.place_root(),
            locals_outward: Vec::new(),
            views: Vec::new(),
        }
    }

    pub fn bound_to(mut self, local: &TypedExpr, bound: &TypedExpr) -> Self {
        let moves_into_local = std::ptr::eq(self.value, bound);
        if moves_into_local {
            self.owner = local.place_root();
        } else {
            self.locals_outward.extend(local.place_root());
        }
        self
    }

    pub fn viewed_by(mut self, view: &'e TypedExpr) -> Self {
        self.views.push(view);
        self
    }

    pub fn value(&self) -> &'e TypedExpr {
        self.value
    }

    pub fn innermost_local(&self) -> Option<BindingId> {
        self.locals().next()
    }

    pub fn locals(&self) -> impl Iterator<Item = BindingId> {
        (self.owner.into_iter()).chain(self.locals_outward.iter().copied())
    }

    pub fn views(&self) -> &[&'e TypedExpr] {
        &self.views
    }
}
