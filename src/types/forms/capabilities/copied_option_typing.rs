use super::{LiteralKinds, OptionShapes, SmallCopies, SyntheticCalls, UnknownResolution};

pub(in crate::types) trait CopiedOptionTyping:
    UnknownResolution + OptionShapes + LiteralKinds + SmallCopies + SyntheticCalls
{
}

impl<C> CopiedOptionTyping for C where
    C: UnknownResolution + OptionShapes + LiteralKinds + SmallCopies + SyntheticCalls
{
}
