use std::rc::Rc;

use rustc_hash::{FxBuildHasher, FxHashMap, FxHashSet};

use super::Expander;
use super::budget_arena::BudgetId;
use super::compile_time_check::program_only_problems::ProgramOnlyProblems;
use super::macro_runtime::MacroRun;
use super::problems::ExpandProblems;
use super::top_level_check::TopLevelCheck;
use crate::core::{BindingId, Declaration, Expr};
use crate::diagnostic::Diagnostic;
use crate::interpret::Value;
use crate::reader::Form;
use crate::scope::{LargestCandidates, Phase};
use crate::source::Span;

#[derive(Clone, serde::Serialize, serde::Deserialize)]
enum GlobalState {
    Pending { value: Form, budget: BudgetId },
    Lowering,
    Lowered(Rc<Expr>),
    Failed,
    FailedDefinition(Declaration),
}

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct GlobalTable {
    states: FxHashMap<BindingId, GlobalState>,
    values: FxHashMap<BindingId, Value>,
    evaluating: FxHashSet<BindingId>,
    compile_time_checks: FxHashMap<BindingId, CompileTimeCheck>,
    failed_definition_count: usize,
    saved_lowered: LoweredGlobals,
}

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
struct LoweredGlobals(Vec<BindingId>);

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CompileTimeCheck {
    InProgress,
    Passed,
    Failed,
}

impl GlobalTable {
    #[cfg(test)]
    pub fn holds_no_value(&self) -> bool {
        self.values.is_empty()
    }

    pub fn take_values(&mut self) -> Vec<(BindingId, Value)> {
        let mut values: Vec<(BindingId, Value)> =
            std::mem::take(&mut self.values).into_iter().collect();
        values.sort_by_key(|(binding, _)| *binding);
        values
    }

    pub fn add_pending(&mut self, binding: BindingId, value: Form, budget: BudgetId) {
        self.states
            .insert(binding, GlobalState::Pending { value, budget });
    }

    pub fn compile_time_check(&self, binding: BindingId) -> Option<CompileTimeCheck> {
        self.compile_time_checks.get(&binding).copied()
    }

    pub fn record_compile_time_check(&mut self, binding: BindingId, check: CompileTimeCheck) {
        self.compile_time_checks.insert(binding, check);
    }

    pub fn macro_helpers(&self) -> FxHashSet<BindingId> {
        let checks = &self.compile_time_checks;
        let passed = checks
            .iter()
            .filter(|(_, check)| **check == CompileTimeCheck::Passed)
            .map(|(binding, _)| *binding);
        let mut helpers = FxHashSet::with_capacity_and_hasher(checks.len(), FxBuildHasher);
        helpers.extend(passed);
        helpers
    }

    pub fn record_failed_definition(&mut self, binding: BindingId, declaration: Declaration) {
        self.states
            .insert(binding, GlobalState::FailedDefinition(declaration));
        self.failed_definition_count += 1;
    }

    pub fn forget_failed_definition(&mut self, binding: BindingId) {
        self.states.remove(&binding);
        self.failed_definition_count -= 1;
    }

    pub fn has_failed_definitions(&self) -> bool {
        self.failed_definition_count > 0
    }

    pub fn failed_macro_use(&self, lookup: &LargestCandidates<'_>) -> Option<BindingId> {
        if !self.has_failed_definitions() {
            return None;
        }
        lookup.bound_where(|binding| self.is_failed_macro_definition(binding))
    }

    fn is_failed_macro_definition(&self, binding: BindingId) -> bool {
        matches!(
            self.states.get(&binding),
            Some(GlobalState::FailedDefinition(Declaration::Macro))
        )
    }

    pub fn is_failed_definition(&self, binding: BindingId) -> bool {
        matches!(
            self.states.get(&binding),
            Some(GlobalState::FailedDefinition(_))
        )
    }

    pub fn has_failed(&self, binding: BindingId) -> bool {
        matches!(self.states.get(&binding), Some(GlobalState::Failed))
    }

    pub fn save_lowered<'m>(
        &mut self,
        definitions: impl Iterator<Item = (BindingId, &'m Rc<Expr>)>,
    ) {
        let states = std::mem::take(&mut self.states);
        let mut lowered: Vec<BindingId> = definitions
            .filter(|(binding, value)| {
                states
                    .get(binding)
                    .is_some_and(|state| state.is_lowered_to(value))
            })
            .map(|(binding, _)| binding)
            .collect();
        assert_eq!(
            lowered.len(),
            states.len(),
            "every global to save is lowered to the expression of its definition"
        );
        lowered.sort_unstable();
        self.saved_lowered = LoweredGlobals(lowered);
    }

    pub fn restore_lowered<'m>(
        &mut self,
        definitions: impl Iterator<Item = (BindingId, &'m Rc<Expr>)>,
    ) {
        let lowered = std::mem::take(&mut self.saved_lowered);
        for (binding, value) in definitions.filter(|(binding, _)| lowered.contains(*binding)) {
            self.states
                .insert(binding, GlobalState::Lowered(Rc::clone(value)));
        }
    }
}

impl GlobalState {
    fn is_lowered_to(&self, value: &Rc<Expr>) -> bool {
        matches!(self, Self::Lowered(expr) if Rc::ptr_eq(expr, value))
    }
}

impl LoweredGlobals {
    fn contains(&self, binding: BindingId) -> bool {
        self.0.binary_search(&binding).is_ok()
    }
}

impl Expander<'_> {
    pub(super) fn lowered_global(
        &mut self,
        binding: BindingId,
        span: Span,
    ) -> Result<Rc<Expr>, Diagnostic> {
        self.decode_saved_global(binding);
        match self
            .tables
            .globals
            .states
            .insert(binding, GlobalState::Lowering)
        {
            Some(GlobalState::Pending { value, budget }) => {
                self.spending(budget, |expander| expander.lower_global(binding, &value))
            }
            Some(GlobalState::Lowered(expr)) => {
                self.tables
                    .globals
                    .states
                    .insert(binding, GlobalState::Lowered(Rc::clone(&expr)));
                Ok(expr)
            }
            Some(failed @ (GlobalState::Failed | GlobalState::FailedDefinition(_))) => {
                self.tables.globals.states.insert(binding, failed);
                Err(ExpandProblems::broken_definition(
                    self.tables.bindings.get(binding).name(),
                    span,
                ))
            }
            Some(GlobalState::Lowering) => Err(ExpandProblems::compile_time_cycle(
                self.tables.bindings.get(binding).name(),
                span,
            )),
            None => {
                self.tables.globals.states.remove(&binding);
                let method = self.tables.bindings.get(binding);
                Err(ProgramOnlyProblems::trait_method(method, span))
            }
        }
    }

    fn decode_saved_global(&mut self, binding: BindingId) {
        let states = &mut self.tables.globals.states;
        if !states.contains_key(&binding)
            && let Some(value) = self.saved_definitions.value_of(binding)
        {
            states.insert(binding, GlobalState::Lowered(value));
        }
    }

    pub(super) fn evaluate_global(
        &mut self,
        binding: BindingId,
        span: Span,
    ) -> Result<Value, Diagnostic> {
        if let Some(value) = self.tables.globals.values.get(&binding) {
            return Ok(value.clone());
        }
        if let Some(value) = self.macro_code.saved_global(binding) {
            self.tables.globals.values.insert(binding, value.clone());
            return Ok(value);
        }
        if !self.tables.globals.evaluating.insert(binding) {
            return Err(ExpandProblems::compile_time_cycle(
                self.tables.bindings.get(binding).name(),
                span,
            ));
        }
        let result = self.lowered_global(binding, span).and_then(|expr| {
            let steps = self.limits.budgets.current().steps();
            let runtime = self.macro_code.runtime();
            runtime.evaluate(&expr, MacroRun::new(self, span, steps))
        });
        self.tables.globals.evaluating.remove(&binding);
        let value = result?;
        self.tables.globals.values.insert(binding, value.clone());
        Ok(value)
    }

    fn lower_global(&mut self, binding: BindingId, form: &Form) -> Result<Rc<Expr>, Diagnostic> {
        let outer_phase = std::mem::replace(&mut self.context.phase, Phase::Runtime);
        let errors_before = self.reports.recovered.mark();
        let lowered = self.with_fresh_type_note(|expander| expander.lower_expr(form));
        self.context.phase = outer_phase;
        match lowered {
            Ok(expr) => {
                if let Some(first_error) = self.reports.recovered.take_first_since(errors_before) {
                    self.tables
                        .globals
                        .states
                        .insert(binding, GlobalState::Failed);
                    return Err(first_error);
                }
                TopLevelCheck.value(&expr)?;
                let expr = Rc::new(expr);
                self.tables
                    .globals
                    .states
                    .insert(binding, GlobalState::Lowered(Rc::clone(&expr)));
                Ok(expr)
            }
            Err(diagnostic) => {
                self.tables
                    .globals
                    .states
                    .insert(binding, GlobalState::Failed);
                Err(diagnostic)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::core::{
        BindingArena, BindingInfo, BindingKind, ExprKind, Leaf, Literal, ModuleId, ModulePath,
    };
    use crate::expand::{FixtureRuntime, PreludeState};
    use crate::modules::ModuleSources;
    use crate::source::{SourceId, SourceMap};

    struct SavedGlobalFixture;

    impl SavedGlobalFixture {
        const ENTRY: &str = "global-user";

        fn with_loaded_expander(run: impl FnOnce(&mut Expander<'_>, SourceId)) {
            let state = PreludeState::load(PreludeState::build(&FixtureRuntime).save().leak())
                .expect("the saved prelude loads");
            let mut sources = SourceMap::default();
            let entry = sources.add(Self::ENTRY, "");
            let module_sources = ModuleSources::new(PathBuf::new(), PathBuf::new());
            let mut expander =
                Expander::new(&mut sources, module_sources, &FixtureRuntime).with_prelude(state);
            expander.load_source_module(ModulePath::new(Self::ENTRY), &[entry]);
            run(&mut expander, entry);
        }

        fn find(bindings: &BindingArena, name: &str, kind: fn(BindingKind) -> bool) -> BindingId {
            let mut found = bindings.ids().filter(|binding| {
                let info = bindings.get(*binding);
                info.name() == name && kind(info.kind())
            });
            found.next().expect("the prelude binds the name")
        }
    }

    #[test]
    fn evaluating_a_saved_global_decodes_its_value_without_lowering_it() {
        SavedGlobalFixture::with_loaded_expander(|expander, entry| {
            let is_global = |kind| matches!(kind, BindingKind::Global(_));
            let helper = SavedGlobalFixture::find(&expander.tables.bindings, "map-list", is_global);
            expander
                .evaluate_global(helper, Span::new(entry, 0..0))
                .unwrap_or_else(|_| panic!("map-list evaluates"));
            assert!(!expander.tables.globals.states.contains_key(&helper));
            assert!(expander.tables.globals.values.contains_key(&helper));
        });
    }

    struct Definitions {
        bindings: BindingArena,
        values: Vec<(BindingId, Rc<Expr>)>,
    }

    impl Definitions {
        fn new() -> Self {
            Self {
                bindings: BindingArena::default(),
                values: Vec::new(),
            }
        }

        fn define(&mut self, name: &str) -> BindingId {
            let kind = BindingKind::Global(ModuleId::new(0));
            let binding = self.bindings.add(BindingInfo::new(name.into(), kind, None));
            let span = Span::new(SourceId::new(0), 0..0);
            let value = Expr::new(ExprKind::Leaf(Leaf::Literal(Literal::Bool(true))), span);
            self.values.push((binding, Rc::new(value)));
            binding
        }

        fn lower(&self, table: &mut GlobalTable, binding: BindingId) {
            table.states.insert(
                binding,
                GlobalState::Lowered(Rc::clone(self.value(binding))),
            );
        }

        fn value(&self, binding: BindingId) -> &Rc<Expr> {
            &self
                .values
                .iter()
                .find(|(defined, _)| *defined == binding)
                .expect("the binding is defined")
                .1
        }

        fn out_of_id_order(&self) -> impl Iterator<Item = (BindingId, &Rc<Expr>)> {
            self.values
                .iter()
                .rev()
                .map(|(binding, value)| (*binding, value))
        }
    }

    #[test]
    fn a_restore_brings_back_only_the_lowered_globals() {
        let mut definitions = Definitions::new();
        let lowered = [definitions.define("fuel"), definitions.define("range")];
        let method = definitions.define("charge");
        let mut built = GlobalTable::default();
        lowered
            .iter()
            .for_each(|binding| definitions.lower(&mut built, *binding));
        built.save_lowered(definitions.out_of_id_order());
        built.restore_lowered(definitions.out_of_id_order());
        assert!(
            lowered.iter().all(|binding| {
                built.states[binding].is_lowered_to(definitions.value(*binding))
            })
        );
        assert!(!built.states.contains_key(&method));
    }

    #[test]
    fn a_save_leaves_no_state_behind() {
        let mut definitions = Definitions::new();
        let binding = definitions.define("fuel");
        let mut table = GlobalTable::default();
        definitions.lower(&mut table, binding);
        table.save_lowered(definitions.out_of_id_order());
        assert!(table.states.is_empty());
    }

    #[test]
    #[should_panic(
        expected = "every global to save is lowered to the expression of its definition"
    )]
    fn a_global_lowered_to_another_expression_stops_the_save() {
        let mut definitions = Definitions::new();
        let binding = definitions.define("fuel");
        let mut table = GlobalTable::default();
        let copy = Expr::clone(definitions.value(binding));
        table
            .states
            .insert(binding, GlobalState::Lowered(Rc::new(copy)));
        table.save_lowered(definitions.out_of_id_order());
    }
}
