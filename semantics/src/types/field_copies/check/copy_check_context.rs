use super::copy_context::CopyContext;
use super::copy_failure::CopyFailure;
use super::copy_family::StartedCopies;
use crate::core::{BindingArena, BindingId};
use crate::types::field_copies::PlannedCopy;
use crate::types::program::Definition;

pub(in crate::types) trait CopyCheckContext {
    fn copy_context(&mut self) -> &mut CopyContext;
    fn copied_bindings(&mut self) -> &mut BindingArena;
    fn pin_copy(&mut self, copy: BindingId, planned: &PlannedCopy);
    fn start_copies(&mut self, copies: &[&Definition]) -> StartedCopies;
    fn finish_copies(&mut self, copies: &[BindingId], started: &mut StartedCopies);
    fn report_copies(&mut self, failures: &[CopyFailure<'_>]);
}
