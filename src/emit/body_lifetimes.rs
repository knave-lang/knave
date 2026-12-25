use std::rc::Rc;

use super::fresh_lifetimes::FreshLifetimes;

#[derive(Default)]
pub struct BodyLifetimes {
    shared: Option<String>,
    in_scope: Option<Rc<FreshLifetimes>>,
}

impl BodyLifetimes {
    pub fn new(shared: Option<String>, in_scope: &Rc<FreshLifetimes>) -> Self {
        Self {
            shared,
            in_scope: Some(Rc::clone(in_scope)),
        }
    }

    pub fn shared(&self) -> Option<&str> {
        self.shared.as_deref()
    }

    pub fn in_scope(&self) -> Option<Rc<FreshLifetimes>> {
        self.in_scope.clone()
    }
}
