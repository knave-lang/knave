use crate::core::BindingId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ParameterPlace {
    pub function: BindingId,
    pub position: usize,
}
