use crate::core::BindingId;
use crate::types::ty::{Bound, Type};

pub(in crate::types) trait TraitSatisfaction {
    fn trait_at_path(&self, path: &str) -> Option<BindingId>;
    fn satisfies(&self, bound: &Bound, implementor: &Type) -> bool;
    fn fitting_arguments(&self, bound: &Bound, implementor: &Type) -> Vec<Type>;
}
