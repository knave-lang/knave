use crate::types::PassedCall;

#[derive(Clone, Copy)]
pub enum BodyEntry<'w> {
    ParameterIsTheSource,
    Loop,
    Passed(PassedCall<'w>, usize),
    SourceIsUnknown,
}
