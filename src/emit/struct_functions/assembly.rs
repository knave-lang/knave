use rustc_hash::FxHashMap;

use super::assembly_form::AssemblyForm;
use crate::types::{GenericId, Scheme, SchemeBindings, Type, TypedExpr};

pub(super) struct Assembly<'e> {
    pub(super) result: Type,
    pub(super) parts: Vec<(Type, &'e TypedExpr)>,
    pub(super) form: AssemblyForm,
}

impl Assembly<'_> {
    pub(super) fn bound(declared: &Type, actual: &Type) -> FxHashMap<GenericId, Type> {
        SchemeBindings::new(&Scheme::monomorphic(declared.clone())).by_generic(actual)
    }
}
