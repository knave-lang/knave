use crate::types::PassedCall;

#[derive(Clone, Copy)]
pub(super) struct CallbackInput<'e> {
    pub call: PassedCall<'e>,
    pub callback: usize,
    pub input: usize,
}
