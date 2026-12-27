use crate::ownership::dropped_value::DroppedValue;

pub struct EscapedTemporary {
    pub value: DroppedValue,
    pub escapes_every_call: bool,
}
