use super::{CopyValues, OptionShapes, UnknownResolution};
use crate::types::forms::SyntheticCalls;

pub(in crate::types) trait CopiedOptionTyping:
    UnknownResolution + OptionShapes + CopyValues + SyntheticCalls
{
}

impl<C> CopiedOptionTyping for C where
    C: UnknownResolution + OptionShapes + CopyValues + SyntheticCalls
{
}
