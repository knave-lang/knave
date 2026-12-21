use crate::state::bindings::ProgramBindings;
use crate::state::modules::ModuleGraph;

pub struct ExpansionReading<'a, 's> {
    pub bindings: &'a ProgramBindings,
    pub modules: &'a ModuleGraph<'s>,
}
