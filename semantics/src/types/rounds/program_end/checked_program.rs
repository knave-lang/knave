use rustc_hash::FxHashMap;

use crate::core::{BindingId, CoreModule};
use crate::types::typed::{ClosureType, TypedDefinition};

#[derive(Clone, Copy)]
pub(in crate::types) struct CheckedProgram<'c> {
    pub(in crate::types) modules: &'c [CoreModule],
    pub(in crate::types) definitions: &'c FxHashMap<BindingId, TypedDefinition>,
    pub(in crate::types) closures: &'c [ClosureType],
}
