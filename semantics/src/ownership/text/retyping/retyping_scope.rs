use rustc_hash::FxHashSet;

use super::declared_signatures::DeclaredSignatures;
use super::slot_types::SlotTypes;
use crate::core::BindingId;
use crate::ownership::text::text_program::sites::Sites;
use crate::ownership::text::written_bindings::WrittenBindings;
use crate::types::TypedProgram;

pub struct RetypingScope<'r, 'g> {
    pub program: &'r TypedProgram,
    pub slots: SlotTypes<'r, 'g>,
    pub sites: &'r Sites,
    pub written: &'r WrittenBindings,
    pub signatures: &'r DeclaredSignatures,
    pub view_functions: &'r FxHashSet<BindingId>,
}
