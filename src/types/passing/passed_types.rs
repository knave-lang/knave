use crate::types::ty::Type;

pub(in crate::types) struct PassedTypes<'t> {
    pub(in crate::types) parameter: &'t Type,
    pub(in crate::types) argument: &'t Type,
}
