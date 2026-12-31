use super::assembly_form::AssemblyForm;
use crate::types::{Type, TypedExpr};

pub(super) struct Assembly<'e> {
    pub(super) result: Type,
    pub(super) parts: Vec<(Type, &'e TypedExpr)>,
    pub(super) form: AssemblyForm,
}
