use crate::types::PassedCall;

#[derive(Clone, Copy)]
pub enum BodyEntry<'w> {
    Named,
    Loop,
    Passed(PassedCall<'w>, usize),
    Unnamed,
}
