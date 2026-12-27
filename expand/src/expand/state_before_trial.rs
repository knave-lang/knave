mod modules_before_trial;
mod origins_before_trial;
mod problems_before_trial;

use super::Expander;
use super::budget_arena::ArenaMark;
use super::form_budget::AllowanceMark;
use super::globals::GlobalTable;
use super::macro_call::MacroTable;
use super::module_notes::NotesCheckpoint;
use super::names::NameContext;
use super::rejected_definitions::RejectedDefinitions;
use crate::scope::RecordedUses;
use modules_before_trial::ModulesBeforeTrial;
use origins_before_trial::OriginsBeforeTrial;
pub(super) use problems_before_trial::ProblemsBeforeTrial;

pub(super) struct StateBeforeTrial {
    problems: ProblemsBeforeTrial,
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
    modules: ModulesBeforeTrial,
    origins: OriginsBeforeTrial,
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
            modules: ModulesBeforeTrial::of(expander),
            origins: OriginsBeforeTrial::of(&expander.tables.macro_origins),
            budgets: expander.form_budgets.mark(),
        };
        let lowering = LoweringBeforeTrial::UndoneDefinitions(Box::new(definitions));
        Self::with(lowering, expander)
    }

    fn with(lowering: LoweringBeforeTrial, expander: &Expander<'_>) -> Self {
        Self {
            problems: ProblemsBeforeTrial::of(expander),
            rejected_definitions: expander.rejected_definitions.clone(),
            notes: expander.tables.module_notes.log().checkpoint(),
            name_context: expander.name_context.clone(),
            lowering,
        }
    }

    pub(super) fn restore(self, expander: &mut Expander<'_>) {
        self.problems.restore(expander);
        expander.tables.module_notes.roll_back(self.notes);
        expander.rejected_definitions = self.rejected_definitions;
        expander.name_context = self.name_context;
        self.lowering.restore(expander);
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
        self.modules.restore(expander);
        self.origins.restore(&mut expander.tables.macro_origins);
        RecordedUses::of(&mut expander.tables.table).resume();
        expander.form_budgets.roll_back(self.budgets);
    }
}
