use super::Expansion;
use crate::bindings::BindingTable;
use crate::macros::MacroTable;
use crate::modules::{ModuleRegistry, SourceMap};
use crate::reports::ProblemReport;
use crate::requests::{Handled, Source};

impl<'s> Handled<Expansion<'s>> for Source<BindingTable> {
    fn handle<'a>(self, expansion: &'a mut Expansion<'s>) -> &'a mut BindingTable {
        &mut expansion.bindings.table
    }
}

impl<'s> Handled<Expansion<'s>> for Source<MacroTable> {
    fn handle<'a>(self, expansion: &'a mut Expansion<'s>) -> &'a mut MacroTable {
        &mut expansion.macros.table
    }
}

impl<'s> Handled<Expansion<'s>> for Source<ModuleRegistry> {
    fn handle<'a>(self, expansion: &'a mut Expansion<'s>) -> &'a mut ModuleRegistry {
        &mut expansion.modules.registry
    }
}

impl<'s> Handled<Expansion<'s>> for Source<SourceMap> {
    fn handle<'a>(self, expansion: &'a mut Expansion<'s>) -> &'a mut SourceMap {
        expansion.modules.sources
    }
}

impl<'s> Handled<Expansion<'s>> for Source<ProblemReport> {
    fn handle<'a>(self, expansion: &'a mut Expansion<'s>) -> &'a mut ProblemReport {
        &mut expansion.reports.problems
    }
}
