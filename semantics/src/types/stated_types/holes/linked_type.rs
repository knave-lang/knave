use crate::types::ty::Type;

pub(in crate::types::stated_types) struct LinkedType {
    pub(in crate::types::stated_types) opened: Type,
    pub(in crate::types::stated_types) known: Type,
}
