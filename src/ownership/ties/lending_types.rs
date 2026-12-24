use crate::types::Type;

pub trait LendingTypes {
    fn include(&self, ty: &Type) -> bool;

    fn include_behind(&self, referent: &Type) -> bool;

    fn include_apart_from_variables(&self, parameter: &Type) -> bool;
}
