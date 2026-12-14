mod current;
mod host;
mod kernel_forms;
mod lowering;
mod macros;
mod modules;
mod scopes;
mod sources;
mod views;

use crate::requests::ExpansionContext;
use crate::state::bindings::ProgramBindings;
use crate::state::macros::MacroRecords;
use crate::state::modules::{ModuleGraph, SourceMap};
use crate::state::reports::Reports;

pub struct Expansion<'s> {
    pub bindings: ProgramBindings,
    pub macros: MacroRecords,
    pub modules: ModuleGraph<'s>,
    pub reports: Reports,
    pub context: ExpansionContext,
}

impl<'s> Expansion<'s> {
    pub fn new(sources: &'s mut SourceMap) -> Self {
        Self {
            bindings: ProgramBindings::default(),
            macros: MacroRecords::default(),
            modules: ModuleGraph::new(sources),
            reports: Reports::default(),
            context: ExpansionContext::default(),
        }
    }
}
