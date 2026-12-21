use crate::state::bindings::ProgramBindings;
use crate::state::macros::MacroRecords;
use crate::state::modules::ModuleGraph;
use crate::state::reports::Reports;

pub struct ExpansionGroups<'s> {
    pub bindings: ProgramBindings,
    pub macros: MacroRecords,
    pub modules: ModuleGraph<'s>,
    pub reports: Reports,
}
