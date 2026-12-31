use super::moved_values::FieldPath;
use super::undivided_value::UndividedValue;

pub struct CapturedPart {
    pub path: FieldPath,
    pub undivided: Option<UndividedValue>,
    pub is_decided: bool,
}
