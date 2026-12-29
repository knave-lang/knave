use super::pasted_type::PastedType;

pub(super) struct ShownReadMismatch {
    pub(super) owner: String,
    pub(super) field: String,
    pub(super) read: PastedType,
    pub(super) bound: PastedType,
}
