use crate::types::forms::{CopyValues, OptionShapes, SyntheticCalls, UnknownResolution};

pub(in crate::types) trait CopiedOptionTyping:
    UnknownResolution + OptionShapes + CopyValues + SyntheticCalls
{
}

impl<C> CopiedOptionTyping for C where
    C: UnknownResolution + OptionShapes + CopyValues + SyntheticCalls
{
}
