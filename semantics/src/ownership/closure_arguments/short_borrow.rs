use crate::ownership::dropped_value::DroppedValue;
use crate::source::Span;

pub enum ShortBorrow {
    Dropped(DroppedValue),
    Parameter(Span),
}

impl ShortBorrow {
    pub fn is_of_block_local(&self) -> bool {
        matches!(self, Self::Dropped(dropped) if dropped.is_block_local())
    }
}
