use std::rc::Rc;

use super::fresh_lifetimes::FreshLifetimes;
use super::type_parameters::TypeParameters;
use super::types::{RustTypes, SelfNames};
use crate::types::TypedDefinition;

#[derive(Default)]
pub struct BodyNames<'a> {
    self_names: SelfNames,
    type_parameters: TypeParameters<'a>,
    shared_lifetime: Option<String>,
    lifetimes_in_scope: Option<Rc<FreshLifetimes>>,
}

impl<'a> BodyNames<'a> {
    pub fn of_item(
        definition: &'a TypedDefinition,
        shared_lifetime: Option<String>,
        lifetimes_in_scope: &Rc<FreshLifetimes>,
    ) -> Self {
        Self {
            self_names: SelfNames::Keyword,
            type_parameters: TypeParameters::new(&definition.scheme.params),
            shared_lifetime,
            lifetimes_in_scope: Some(Rc::clone(lifetimes_in_scope)),
        }
    }

    pub fn of_nested_function(&self) -> Self {
        Self {
            self_names: SelfNames::Redeclared,
            type_parameters: self.type_parameters,
            ..Self::default()
        }
    }

    pub(super) fn type_parameters(&self) -> TypeParameters<'a> {
        self.type_parameters
    }

    pub fn shared_lifetime(&self) -> Option<&str> {
        self.shared_lifetime.as_deref()
    }

    pub fn apply_to<'p>(&self, types: &RustTypes<'p>) -> RustTypes<'p> {
        types
            .naming_self(self.self_names)
            .avoiding_lifetimes(self.lifetimes_in_scope.clone())
    }
}
