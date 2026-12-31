use crate::types::forms::{IteratorShapes, SyntheticCalls};

pub(in crate::types) trait MapIterationTyping:
    IteratorShapes + SyntheticCalls
{
}

impl<C> MapIterationTyping for C where C: IteratorShapes + SyntheticCalls {}
