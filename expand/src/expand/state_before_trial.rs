use super::Expander;
use super::budget_arena::ArenaMark;
use super::form_budget::AllowanceMark;
use super::globals::GlobalTable;
use super::macro_call::MacroTable;
use super::module_notes::NotesCheckpoint;
use super::names::NameContext;
use super::problem_mark::ProblemMark;
use super::problem_report::ReportMark;
use super::rejected_definitions::RejectedDefinitions;

pub(super) struct StateBeforeTrial {
    problems: ReportMark,
    recovered: ProblemMark,
    declared_definitions: usize,
    rejected_definitions: RejectedDefinitions,
    notes: NotesCheckpoint,
    name_context: NameContext,
    lowering: LoweringBeforeTrial,
}

enum LoweringBeforeTrial {
    KeptDefinitions(AllowanceMark),
    UndoneDefinitions(Box<DefinitionsBeforeTrial>),
}

struct DefinitionsBeforeTrial {
    globals: GlobalTable,
    macros: MacroTable,
    budgets: ArenaMark,
}

impl StateBeforeTrial {
    pub(super) fn keeping_lowered_definitions(expander: &Expander<'_>) -> Self {
        let allowance = AllowanceMark::of(expander.form_budgets.current());
        Self::with(LoweringBeforeTrial::KeptDefinitions(allowance), expander)
    }

    pub(super) fn undoing_lowered_definitions(expander: &Expander<'_>) -> Self {
        let definitions = DefinitionsBeforeTrial {
            globals: expander.tables.globals.clone(),
            macros: expander.tables.macros.clone(),
            budgets: expander.form_budgets.mark(),
        };
        let lowering = LoweringBeforeTrial::UndoneDefinitions(Box::new(definitions));
        Self::with(lowering, expander)
    }

    fn with(lowering: LoweringBeforeTrial, expander: &Expander<'_>) -> Self {
        Self {
            problems: expander.problems.mark(),
            recovered: expander.recovered.mark(),
            declared_definitions: expander.declared_definitions.len(),
            rejected_definitions: expander.rejected_definitions.clone(),
            notes: expander.tables.module_notes.log().checkpoint(),
            name_context: expander.name_context.clone(),
            lowering,
        }
    }

    pub(super) fn restore(self, expander: &mut Expander<'_>) {
        self.restore_problems(expander);
        expander.tables.module_notes.roll_back(self.notes);
        expander.rejected_definitions = self.rejected_definitions;
        expander.name_context = self.name_context;
        self.lowering.restore(expander);
    }

    pub(super) fn restore_problems(&self, expander: &mut Expander<'_>) {
        expander.problems.roll_back(self.problems);
        expander.recovered.roll_back(self.recovered);
        expander
            .declared_definitions
            .truncate(self.declared_definitions);
    }
}

impl LoweringBeforeTrial {
    fn restore(self, expander: &mut Expander<'_>) {
        match self {
            Self::KeptDefinitions(allowance) => {
                allowance.restore(expander.form_budgets.current_mut());
            }
            Self::UndoneDefinitions(definitions) => definitions.restore(expander),
        }
    }
}

impl DefinitionsBeforeTrial {
    fn restore(self, expander: &mut Expander<'_>) {
        expander.tables.globals = self.globals;
        expander.tables.macros = self.macros;
        expander.form_budgets.roll_back(self.budgets);
    }
}
