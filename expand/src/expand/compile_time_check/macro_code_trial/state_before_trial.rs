use crate::expand::Expander;
use crate::expand::form_budget::FormBudget;
use crate::expand::globals::GlobalTable;
use crate::expand::macro_call::MacroTable;
use crate::expand::module_notes::NotesCheckpoint;
use crate::expand::names::NameContext;
use crate::expand::problem_mark::ProblemMark;
use crate::expand::problem_report::ReportMark;

pub(super) struct StateBeforeTrial {
    problems: ReportMark,
    recovered: ProblemMark,
    declared_definitions: usize,
    notes: NotesCheckpoint,
    budget: FormBudget,
    step_limit: u64,
    name_context: NameContext,
    globals: GlobalTable,
    macros: MacroTable,
}

impl StateBeforeTrial {
    pub(super) fn of(expander: &mut Expander<'_>) -> Self {
        let budget = expander.form_budgets.current().clone();
        Self {
            problems: expander.problems.mark(),
            recovered: expander.recovered.mark(),
            declared_definitions: expander.declared_definitions.len(),
            notes: expander.tables.module_notes.log().checkpoint(),
            step_limit: budget.steps().limit(),
            budget,
            name_context: std::mem::replace(&mut expander.name_context, NameContext::of_trial()),
            globals: expander.tables.globals.clone(),
            macros: expander.tables.macros.clone(),
        }
    }

    pub(super) fn restore(self, expander: &mut Expander<'_>) {
        expander.problems.roll_back(self.problems);
        expander.recovered.roll_back(self.recovered);
        expander
            .declared_definitions
            .truncate(self.declared_definitions);
        expander.tables.module_notes.roll_back(self.notes);
        self.budget.steps().set_limit(self.step_limit);
        *expander.form_budgets.current() = self.budget;
        expander.name_context = self.name_context;
        expander.tables.globals = self.globals;
        expander.tables.macros = self.macros;
    }
}
