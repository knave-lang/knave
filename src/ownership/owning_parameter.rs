use super::ownership_cause::OwnershipCause;

pub struct OwningParameter<'p> {
    pub function: &'p str,
    pub parameter: &'p str,
    pub cause: OwnershipCause,
}
