use super::planned_copy::PlannedCopy;
use crate::core::BindingArena;
use crate::diagnostic::Diagnostics;
use crate::types::graph::Definition;
use crate::types::typed::TypedDefinition;

pub(in crate::types) type CheckedCopy = (Option<TypedDefinition>, Diagnostics);

pub(in crate::types) trait CopyCheckContext {
    fn copied_bindings(&mut self) -> &mut BindingArena;
    fn check_copy(&mut self, copy: &PlannedCopy, definition: &Definition) -> CheckedCopy;
    fn report_copies(&mut self, failures: &[(&PlannedCopy, Diagnostics)]);
}
