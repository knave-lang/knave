use super::scope_end::YieldingForm;
use crate::core::BindingId;

#[derive(Clone, Copy)]
pub enum Keeper {
    Value(BindingId),
    Form(YieldingForm),
}
