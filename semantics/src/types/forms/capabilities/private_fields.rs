use crate::types::fields::FieldVisibility;

pub(in crate::types) trait PrivateFields {
    fn field_visibility(&self) -> FieldVisibility<'_>;
}
