use crate::core::BindingId;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct FunctionParameter {
    pub(super) function: BindingId,
    pub(super) position: usize,
}
