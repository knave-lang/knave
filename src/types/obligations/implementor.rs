use crate::types::ty::{Scheme, Type};

#[derive(Clone)]
pub struct Implementor {
    pub scheme: Scheme,
    pub argument: Option<Type>,
}
