use crate::core::BindingId;

#[derive(Clone, Copy)]
pub(in crate::types) struct PassingStep {
    pub(in crate::types) caller: BindingId,
    pub(in crate::types) callee: BindingId,
    pub(in crate::types) local: Option<BindingId>,
}
