use crate::types::{RustTypeTable, Type};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextHolder {
    Vector,
    Iterator,
    Option,
    Other,
}

impl TextHolder {
    pub fn of(holder: &Type, rust_types: &RustTypeTable) -> Self {
        match holder.innermost_referent() {
            Type::Named(name, _) if rust_types.is_vector(*name) => Self::Vector,
            Type::Named(name, _) if rust_types.iterator_binding() == Some(*name) => Self::Iterator,
            Type::Named(name, _) if rust_types.option_binding() == Some(*name) => Self::Option,
            _ => Self::Other,
        }
    }
}
