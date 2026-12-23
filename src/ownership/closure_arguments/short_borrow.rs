use crate::ownership::dropped_value::DroppedValue;
use crate::source::Span;

pub enum ShortBorrow {
    Dropped(DroppedValue),
    Parameter(Span),
}
