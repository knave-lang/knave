use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::method_lifetimes::MethodLifetimes;
use crate::core::BindingId;

#[derive(Default)]
pub struct TraitMethodLifetimes {
    of_methods: FxHashMap<BindingId, Rc<MethodLifetimes>>,
}

impl TraitMethodLifetimes {
    pub fn of(&self, method: BindingId) -> Rc<MethodLifetimes> {
        self.of_methods.get(&method).cloned().unwrap_or_default()
    }
}

impl FromIterator<(BindingId, Rc<MethodLifetimes>)> for TraitMethodLifetimes {
    fn from_iter<I: IntoIterator<Item = (BindingId, Rc<MethodLifetimes>)>>(lifetimes: I) -> Self {
        Self {
            of_methods: lifetimes.into_iter().collect(),
        }
    }
}
