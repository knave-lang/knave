use crate::core::{BindingId, FieldLabel};

pub struct UndividedValue {
    pub owner: BindingId,
    pub depth: usize,
    pub labels_inside: Vec<FieldLabel>,
}
