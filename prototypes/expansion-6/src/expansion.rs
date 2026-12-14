mod current;
mod host;
mod kernel_forms;
mod lowering;
mod macros;
mod modules;
mod scopes;
mod sources;

use crate::bindings::ProgramBindings;
use crate::macros::MacroRecords;
use crate::modules::{ModuleGraph, SourceMap};
use crate::reports::Reports;
use crate::requests::ExpansionContext;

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
