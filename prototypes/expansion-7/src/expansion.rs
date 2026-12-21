mod current;
mod groups;
mod host;
mod kernel_forms;
mod lowering;
mod macros;
mod modules;
mod reading;
mod scopes;
mod sources;
mod views;

pub use groups::ExpansionGroups;
pub use reading::ExpansionReading;

use crate::requests::ExpansionContext;
use crate::state::bindings::ProgramBindings;
use crate::state::macros::MacroRecords;
use crate::state::modules::{ModuleGraph, SourceMap};
use crate::state::reports::Reports;

pub struct Expansion<'s> {
    bindings: ProgramBindings,
    macros: MacroRecords,
    modules: ModuleGraph<'s>,
    reports: Reports,
    context: ExpansionContext,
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

    pub fn reading(&self) -> ExpansionReading<'_, 's> {
        ExpansionReading {
            bindings: &self.bindings,
            modules: &self.modules,
        }
    }

    pub fn into_groups(self) -> ExpansionGroups<'s> {
        ExpansionGroups {
            bindings: self.bindings,
            macros: self.macros,
            modules: self.modules,
            reports: self.reports,
        }
    }
}
