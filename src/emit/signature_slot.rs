#[derive(Clone, Copy)]
pub(super) enum SignatureSlot {
    Parameter(usize),
    Result,
}
