use std::rc::Rc;

use super::fresh_lifetimes::FreshLifetimes;
use super::types::{RustTypes, SelfNames};

#[derive(Default)]
pub struct BodyNames {
    self_names: SelfNames,
    shared_lifetime: Option<String>,
    lifetimes_in_scope: Option<Rc<FreshLifetimes>>,
}

impl BodyNames {
    pub fn of_item(
        shared_lifetime: Option<String>,
        lifetimes_in_scope: &Rc<FreshLifetimes>,
    ) -> Self {
        Self {
            self_names: SelfNames::Keyword,
            shared_lifetime,
            lifetimes_in_scope: Some(Rc::clone(lifetimes_in_scope)),
        }
    }

    pub fn of_nested_function() -> Self {
        Self {
            self_names: SelfNames::Redeclared,
            ..Self::default()
        }
    }

    pub fn shared_lifetime(&self) -> Option<&str> {
        self.shared_lifetime.as_deref()
    }

    pub fn apply_to<'a>(&self, types: &RustTypes<'a>) -> RustTypes<'a> {
        types
            .naming_self(self.self_names)
            .avoiding_lifetimes(self.lifetimes_in_scope.clone())
    }
}
