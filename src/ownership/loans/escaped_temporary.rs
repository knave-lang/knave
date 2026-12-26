use crate::ownership::dropped_value::DroppedValue;

pub struct EscapedTemporary {
    pub value: DroppedValue,
    pub has_a_known_type: bool,
}
