use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::TypedBinder;

#[derive(Default)]
pub struct OwnedLocals {
    bound: FxHashSet<BindingId>,
    replaced: FxHashSet<BindingId>,
}

impl OwnedLocals {
    pub fn bind(&mut self, binding: BindingId) {
        if !self.bound.insert(binding) {
            self.replaced.insert(binding);
        }
    }

    pub fn bind_each(&mut self, parameters: &[TypedBinder]) {
        for parameter in parameters {
            self.bind(parameter.binding);
        }
    }

    pub fn include(&self, binding: BindingId) -> bool {
        self.bound.contains(&binding)
    }

    pub fn is_replaced(&self, binding: BindingId) -> bool {
        self.replaced.contains(&binding)
    }

    pub fn none_is_replaced(&self) -> bool {
        self.replaced.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::OwnedLocals;
    use crate::core::BindingId;

    const REPLACED: BindingId = BindingId::from_index(1);
    const KEPT: BindingId = BindingId::from_index(2);
    const CAPTURED: BindingId = BindingId::from_index(3);

    #[test]
    fn only_a_local_bound_twice_is_replaced() {
        let mut locals = OwnedLocals::default();
        locals.bind(REPLACED);
        locals.bind(KEPT);
        assert!(locals.none_is_replaced());
        locals.bind(REPLACED);
        assert!(!locals.none_is_replaced());
        assert!(locals.is_replaced(REPLACED) && !locals.is_replaced(KEPT));
        assert!(locals.include(KEPT) && !locals.include(CAPTURED));
    }
}
