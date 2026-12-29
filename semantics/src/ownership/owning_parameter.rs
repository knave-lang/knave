use super::ownership_cause::OwnershipCause;
use crate::core::BindingId;

pub struct OwningParameter<'p> {
    pub binding: BindingId,
    pub function: &'p str,
    pub parameter: &'p str,
    pub cause: OwnershipCause,
}
