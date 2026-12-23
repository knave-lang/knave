use super::moved_values::FieldPath;
use crate::types::Type;

pub struct TypedPart {
    pub path: FieldPath,
    pub part_type: Type,
}
