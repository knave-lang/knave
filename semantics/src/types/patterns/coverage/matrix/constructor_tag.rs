use crate::core::BindingId;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(in crate::types::patterns::coverage) enum ConstructorTag {
    Variant { owner: BindingId, index: usize },
    Struct(BindingId),
    Bool(bool),
}
