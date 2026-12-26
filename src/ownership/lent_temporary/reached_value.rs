use crate::core::BindingId;
use crate::types::TypedExpr;

pub struct ReachedValue<'e> {
    value: &'e TypedExpr,
    holders: Vec<BindingId>,
    views: Vec<&'e TypedExpr>,
}

impl<'e> ReachedValue<'e> {
    pub fn of(value: &'e TypedExpr) -> Self {
        Self {
            value,
            holders: value.place_root().into_iter().collect(),
            views: Vec::new(),
        }
    }

    pub fn bound_to(mut self, local: &TypedExpr, bound: &TypedExpr) -> Self {
        let moves_into_local = std::ptr::eq(self.value, bound);
        if moves_into_local {
            self.holders.clear();
        }
        self.holders.extend(local.place_root());
        self
    }

    pub fn viewed_by(mut self, view: &'e TypedExpr) -> Self {
        self.views.push(view);
        self
    }

    pub fn value(&self) -> &'e TypedExpr {
        self.value
    }

    pub fn holders(&self) -> &[BindingId] {
        &self.holders
    }

    pub fn views(&self) -> &[&'e TypedExpr] {
        &self.views
    }
}
