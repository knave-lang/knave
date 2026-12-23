use crate::core::BindingId;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct LiteralPlace {
    pub function: BindingId,
    pub type_parameter: usize,
}
