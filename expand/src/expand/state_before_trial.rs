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
use crate::scope::RecordingMark;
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
    uses: RecordingMark,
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
            uses: RecordingMark::of(&expander.tables.table),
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
        self.uses.restore(&mut expander.tables.table);
        expander.form_budgets.roll_back(self.budgets);
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::rc::Rc;

    use super::StateBeforeTrial;
    use crate::core::{BindingId, BindingInfo, BindingKind, Namespace};
    use crate::expand::{Expander, FixtureRuntime};
    use crate::modules::ModuleSources;
    use crate::reader::Symbol;
    use crate::scope::{Phase, RecordedUses, ScopeSet};
    use crate::source::SourceMap;

    struct TrialFixture<'s> {
        expander: Expander<'s>,
        symbol: Symbol,
        binding: BindingId,
    }

    impl<'s> TrialFixture<'s> {
        fn new(sources: &'s mut SourceMap) -> Self {
            let module_sources = ModuleSources::new(PathBuf::new(), PathBuf::new());
            let mut expander = Expander::new(sources, module_sources, &FixtureRuntime);
            let symbol = Symbol::with_scopes("helper", ScopeSet::default());
            let info = BindingInfo::new("helper".into(), BindingKind::Local, None);
            let binding = expander.tables.bindings.add(info);
            expander
                .tables
                .table
                .bind(&symbol, Namespace::Value, binding, Phase::Runtime)
                .expect("the table is empty");
            Self {
                expander,
                symbol,
                binding,
            }
        }

        fn pause_uses(&mut self) {
            RecordedUses::of(&mut self.expander.tables.table).pause();
        }

        fn undo_a_trial(&mut self) {
            let before = StateBeforeTrial::undoing_lowered_definitions(&self.expander);
            self.pause_uses();
            before.restore(&mut self.expander);
        }

        fn records_a_use(&self) -> bool {
            let table = &self.expander.tables.table;
            table.resolve_use(&self.symbol, Namespace::Value, Phase::Runtime);
            let name = Rc::from(self.symbol.name());
            table
                .visible_names()
                .use_of(name, self.symbol.scopes(), self.binding)
                .expect("the name is bound")
        }
    }

    #[test]
    fn uses_are_recorded_again_after_a_trial() {
        let mut sources = SourceMap::default();
        let mut fixture = TrialFixture::new(&mut sources);
        fixture.undo_a_trial();
        assert!(fixture.records_a_use());
    }

    #[test]
    fn uses_paused_before_a_trial_stay_paused_after_it() {
        let mut sources = SourceMap::default();
        let mut fixture = TrialFixture::new(&mut sources);
        fixture.pause_uses();
        fixture.undo_a_trial();
        assert!(!fixture.records_a_use());
    }
}
