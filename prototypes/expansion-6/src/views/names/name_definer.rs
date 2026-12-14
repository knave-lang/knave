use crate::state::bindings::{Binding, BindingTable};
use crate::state::reports::ProblemReport;
use crate::syntax::Diagnostic;

pub struct NameDefiner<'a> {
    table: &'a mut BindingTable,
    problems: &'a mut ProblemReport,
}

impl<'a> NameDefiner<'a> {
    pub fn new(table: &'a mut BindingTable, problems: &'a mut ProblemReport) -> Self {
        Self { table, problems }
    }

    pub fn define_global(&mut self, name: &str) {
        if self.table.resolve(name).is_some() {
            self.problems
                .report(Diagnostic(format!("{name} is defined twice")));
        }
        self.table.define(name, Binding::Global(name.to_string()));
    }
}
