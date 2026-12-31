mod binder_form;
mod binder_introductions;
mod binder_reach;
mod binder_site;
mod bindings;
mod body_items;
mod budget_arena;
mod builtin_export;
mod call_origins;
mod classified_form;
mod clause_chooser_problems;
mod clause_passing_problems;
mod compile_time_check;
mod context;
mod conversion_problems;
mod declared_rows;
mod declared_trait;
mod def_parts;
mod defining_call;
mod docstring_notes;
mod documented_terms;
mod duplicate_definitions;
mod emptied_modules;
mod enclosing_index;
mod evaluated_forms;
mod expanded_call;
#[cfg(test)]
pub(crate) mod expanded_module;
mod expansion;
mod expansion_limit;
mod expansion_work;
mod expression;
mod failed_definition;
mod field_bound_form;
mod field_keyword;
#[cfg(test)]
mod fixture_runtime;
mod form_budget;
mod generated_entry;
mod globals;
mod hidden_kernel_type;
mod host;
mod impl_problems;
mod imported_members;
mod includes_clause;
mod input_terms;
mod introduced;
mod introduced_name;
mod introduced_names;
mod introducing_macros;
mod lint_records;
mod load_order;
mod loaded_text_modules;
mod local_file_diagnosis;
mod located_places;
mod macro_call;
mod macro_call_lookup;
mod macro_code;
mod macro_function;
mod macro_origin;
mod macro_origins;
mod macro_runtime;
mod macro_trial;
#[cfg(test)]
mod macro_value_limits;
mod mismatch_help;
mod module_body;
mod module_load_site;
mod module_loading;
mod module_notes;
mod module_path_problems;
mod module_survey;
mod names;
mod namespace_problems;
mod noted_term;
mod noted_terms;
mod notes_module;
mod numeric_bound;
mod origin_row;
mod origin_tables;
#[cfg(test)]
mod origins_fixture;
mod own_call_origins;
mod own_introductions;
#[cfg(test)]
mod prelude_drop_audit;
#[cfg(test)]
mod prelude_native_audit;
mod prelude_state;
mod problem_mark;
mod problem_report;
mod problems;
mod program_entry;
mod recorded_inputs;
mod recovered_errors;
mod recur_check;
mod rejected_definitions;
mod rest_of_body;
mod result_printer;
mod returned_arguments;
mod running_calls;
mod rust_form;
mod rust_type;
mod saved_call_origins;
mod saved_definitions;
mod saved_index;
mod saved_introductions;
mod saved_notes;
mod saved_origin_rows;
mod saved_origins;
mod saved_prelude;
mod saved_values;
mod second_module_path;
mod session;
mod set_aside_input;
mod set_aside_problems;
mod shadowed_names;
mod shape;
mod sourced_items;
mod spliced_forms;
mod state_before_trial;
mod structural_path_claim;
mod structural_path_claims;
mod structural_traits;
mod taken_module_problems;
mod text_module_load;
mod text_module_record;
mod text_view;
mod top_level_check;
mod top_level_form;
mod top_level_lookup;
mod trait_methods;
mod try_check;
mod type_expr;
mod type_note;
mod type_parameter_problems;
mod type_parameters;
mod type_placeholder_problems;

use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::{
    BindingArena, BindingId, BindingKind, CoreModule, ModuleId, ModulePath, ModulePaths, Namespace,
};
use crate::diagnostic::{DefinitionErrors, Diagnostics};
use crate::interpret::Value;
use crate::modules::{ModuleOrigin, ModuleRegistry, ModuleSources};
use crate::reader::Form;
use crate::scope::{BindingTable, Phase, ScopeSupply, Scopes};
use crate::source::{SourceId, SourceMap, Span};
use bindings::Bindings;
use budget_arena::BudgetArena;
pub use classified_form::ClassifiedForm;
use docstring_notes::DocstringNotes;
use documented_terms::DocumentedTerms;
use duplicate_definitions::DuplicateDefinitions;
use evaluated_forms::EvaluatedForms;
pub use expansion_work::ExpansionWork;
#[cfg(test)]
pub use fixture_runtime::FixtureRuntime;
pub use generated_entry::GeneratedEntry;
use globals::GlobalTable;
pub use input_terms::InputTerms;
use lint_records::{CompileTimeRoots, LintHandOff, MacroReferences, MemberTables, UsedImports};
use loaded_text_modules::LoadedTextModules;
use macro_call::MacroTable;
pub use macro_call_lookup::MacroCallLookup;
use macro_code::MacroCode;
pub use macro_origin::MacroOrigin;
pub use macro_origins::{MacroCalls, MacroOrigins};
pub use macro_runtime::{MacroRun, MacroRuntime};
use module_notes::{ModuleNotes, NotesCheckpoint};
pub use module_survey::ModuleSurvey;
use names::NameContext;
use noted_term::NotedTerm;
use noted_terms::NotedTerms;
use notes_module::NotesModule;
pub use prelude_state::{PreludeState, UninstalledPrelude, UnreadablePrelude};
use problem_report::ProblemReport;
pub use problems::ExpandProblems;
pub use program_entry::ProgramEntry;
use recorded_inputs::RecordedInputs;
pub use recorded_inputs::{BoundName, LoadedModule};
use recovered_errors::RecoveredErrors;
pub use result_printer::{GeneratedFunction, ResultPrinter};
use saved_definitions::{DefinitionSaver, SavedDefinitions, SavedTables};
pub use saved_definitions::{DefinitionValues, ExportedDefinitions, PendingDefinitions};
pub use saved_prelude::{RuleEntries, RuleEntry, RuleGlobal, SavedPrelude, SavedRules};
pub use session::ExpansionSession;
pub use set_aside_input::SetAsideInput;
pub use set_aside_problems::SetAsideProblems;
pub use shadowed_names::ShadowedNames;
use structural_path_claims::StructuralPathClaims;
use structural_traits::StructuralTraits;
pub use taken_module_problems::TakenModuleProblems;
use top_level_lookup::TopLevelLookup;

pub struct Program {
    pub modules: Vec<CoreModule>,
    pub entry: ProgramEntry,
    pub bindings: BindingArena,
    pub scopes: ScopeSupply,
    pub macro_calls: MacroCalls,
    pub compile_time_roots: CompileTimeRoots,
    pub pending_definitions: PendingDefinitions,
    pub shadowed_names: ShadowedNames,
    pub warnings: Diagnostics,
    pub expansion: ExpansionWork,
}

impl Program {
    pub const WRITTEN_ENTRY_FUNCTION: &str = "main";

    pub fn project_modules(&self) -> impl Iterator<Item = &CoreModule> {
        self.modules.iter().filter(|module| {
            ModuleOrigin::new(&module.path, module.library.as_deref()).is_project()
        })
    }

    pub fn entry_module(&self) -> &CoreModule {
        self.modules
            .iter()
            .find(|module| module.id == self.entry.module)
            .expect("the entry module is expanded")
    }

    pub fn export_named(&self, module: &str, name: &str) -> Option<BindingId> {
        self.modules
            .iter()
            .filter(|candidate| candidate.path.as_str() == module)
            .find_map(|candidate| candidate.exports().binding_named(name, &self.bindings))
    }

    pub fn prelude_macro_helpers(&self) -> FxHashSet<BindingId> {
        let prelude: FxHashSet<ModuleId> = self
            .modules
            .iter()
            .filter(|module| ModuleSources::is_prelude(&module.path))
            .map(|module| module.id)
            .collect();
        let is_prelude_global = |binding: BindingId| {
            matches!(self.bindings.get(binding).kind(),
                BindingKind::Global(module) if prelude.contains(&module))
        };
        self.compile_time_roots
            .ran_where(|binding| self.bindings.is_saved(binding) || is_prelude_global(binding))
    }

    pub fn check_also(&mut self, binding: BindingId) {
        self.pending_definitions
            .restore_checked(&mut self.modules, binding);
    }

    fn written_entry_function(&self) -> Option<BindingId> {
        self.entry_module()
            .definitions()
            .map(|(binding, _)| binding)
            .find(|binding| self.bindings.get(*binding).name() == Self::WRITTEN_ENTRY_FUNCTION)
    }
}

pub struct Expander<'s> {
    sources: &'s mut SourceMap,
    module_sources: ModuleSources,
    modules: ModuleRegistry,
    tables: ExpansionTables,
    current_module: Option<ModuleId>,
    problems: ProblemReport,
    reported_hidden_modules: Vec<std::path::PathBuf>,
    text_modules: LoadedTextModules,
    phase: Phase,
    expansion_depth: usize,
    nesting_depth: usize,
    form_budgets: BudgetArena,
    recovered: RecoveredErrors,
    name_context: NameContext,
    uninstalled_prelude: UninstalledPrelude,
    saved_definitions: SavedDefinitions,
    macro_code: MacroCode<'s>,
    expansion: ExpansionWork,
    evaluated_forms: EvaluatedForms,
    recorded_inputs: RecordedInputs,
    known_templates: rust_form::KnownTemplates,
    declared_definitions: Vec<failed_definition::DeclaredName>,
    rejected_definitions: rejected_definitions::RejectedDefinitions,
    running_calls: running_calls::RunningCalls,
    duplicate_definitions: DuplicateDefinitions,
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(bound(deserialize = "'de: 'static"))]
struct ExpansionTables {
    scopes: Scopes,
    table: BindingTable,
    bindings: BindingArena,
    macros: MacroTable,
    macro_origins: MacroOrigins,
    global_macros: Vec<(crate::core::BindingId, Form)>,
    trait_paths: FxHashMap<crate::core::BindingId, crate::rust_trait_path::RustTraitPath>,
    structural_path_claims: StructuralPathClaims,
    enum_variants: FxHashMap<crate::core::BindingId, Vec<crate::core::BindingId>>,
    variant_fields: FxHashMap<crate::core::BindingId, Vec<Rc<str>>>,
    trait_methods: FxHashMap<crate::core::BindingId, trait_methods::TraitMethods>,
    globals: GlobalTable,
    module_notes: ModuleNotes,
    expanded: FxHashMap<ModuleId, CoreModule>,
    order: Vec<ModuleId>,
}

impl ExpansionTables {
    fn forget_locals(&mut self) {
        let bindings = &self.bindings;
        self.table
            .forget(|binding| matches!(bindings.get(binding).kind(), BindingKind::Local));
    }

    fn save_definitions(&mut self) -> SavedTables {
        let mut saver = DefinitionSaver::new(&self.bindings);
        let emptied = saver.take_from_prelude(&mut self.expanded);
        saver.set_aside_emptied_modules(&mut self.expanded, emptied);
        saver.finish()
    }

    fn save_lowered_globals(&mut self) {
        let definitions = self.expanded.values().flat_map(CoreModule::definitions);
        self.globals.save_lowered(definitions);
    }

    fn restore_lowered_globals(&mut self) {
        let definitions = self.expanded.values().flat_map(CoreModule::definitions);
        self.globals.restore_lowered(definitions);
    }
}

impl<'s> Expander<'s> {
    pub fn new(
        sources: &'s mut SourceMap,
        module_sources: ModuleSources,
        runtime: &'s dyn MacroRuntime,
    ) -> Self {
        Self {
            sources,
            module_sources,
            modules: ModuleRegistry::default(),
            tables: ExpansionTables::default(),
            current_module: None,
            problems: ProblemReport::default(),
            reported_hidden_modules: Vec::new(),
            text_modules: LoadedTextModules::default(),
            phase: Phase::Runtime,
            expansion_depth: 0,
            nesting_depth: 0,
            form_budgets: BudgetArena::default(),
            recovered: RecoveredErrors::default(),
            name_context: NameContext::default(),
            uninstalled_prelude: UninstalledPrelude::default(),
            saved_definitions: SavedDefinitions::default(),
            macro_code: MacroCode::new(runtime),
            expansion: ExpansionWork::default(),
            evaluated_forms: EvaluatedForms::default(),
            recorded_inputs: RecordedInputs::default(),
            known_templates: Default::default(),
            declared_definitions: Vec::new(),
            rejected_definitions: Default::default(),
            running_calls: running_calls::RunningCalls::default(),
            duplicate_definitions: DuplicateDefinitions::default(),
        }
    }

    pub fn evaluating(self, spans: impl IntoIterator<Item = Span>) -> Self {
        Self {
            evaluated_forms: EvaluatedForms::new(spans),
            ..self
        }
    }

    #[cfg(test)]
    pub(crate) fn take_diagnostics_with_code(
        &mut self,
        code: &crate::diagnostic::DiagnosticCode,
    ) -> Vec<crate::diagnostic::Diagnostic> {
        self.take_diagnostics()
            .in_source_order()
            .into_iter()
            .filter(|diagnostic| diagnostic.code() == Some(code))
            .cloned()
            .collect()
    }

    pub fn with_prelude(self, prelude: PreludeState) -> Self {
        Self {
            uninstalled_prelude: UninstalledPrelude::new(prelude),
            ..self
        }
    }

    #[inline(never)]
    pub fn expand(mut self, path: ModulePath, entry: SourceId) -> Result<Program, Diagnostics> {
        let entry = self.load_source_module(path, &[entry]);
        self.into_program(entry)
    }

    fn into_program(mut self, entry: ModuleId) -> Result<Program, Diagnostics> {
        let diagnostics = self.take_diagnostics();
        let mut modules = self.take_modules();
        let mut pending_definitions = PendingDefinitions::new(
            self.saved_definitions,
            std::mem::take(&mut self.tables.order),
        );
        pending_definitions.restore_reached(&mut modules, &self.tables.bindings);
        let references = MacroReferences::new(&self.tables.table, &self.tables.bindings);
        let members = MemberTables::new(&self.tables.bindings, &self.tables.trait_methods);
        let read_out = UsedImports::new(self.tables.table.visible_names(), members, &self.modules);
        let hand_off = LintHandOff::new(references, read_out, self.tables.macros.ready());
        let named = hand_off.hand_to(&mut modules, &mut self.tables.module_notes, self.sources);
        let top_level =
            TopLevelLookup::new(&self.tables.table, &self.modules, &self.tables.bindings);
        let shadowed_names = ShadowedNames::of(&modules, &top_level);
        let module_paths = modules.iter().map(|module| (module.id, &module.path));
        (self.tables.bindings.origins_mut()).set_module_paths(ModulePaths::new(module_paths));
        (self.macro_code.runtime()).observe_macros(&mut self.tables.macros.ready());
        let mut program = Program {
            modules,
            entry: ProgramEntry {
                module: entry,
                function: None,
            },
            bindings: self.tables.bindings,
            scopes: self.tables.scopes.supply(),
            compile_time_roots: CompileTimeRoots::new(self.tables.globals.macro_helpers(), named),
            pending_definitions,
            shadowed_names,
            macro_calls: std::mem::take(&mut self.tables.macro_origins).into_calls(),
            warnings: DefinitionErrors::keep_first_calls(self.problems.take_warnings()),
            expansion: self.expansion,
        };
        program.entry.function = program.written_entry_function();
        diagnostics.into_result(program)
    }

    fn take_diagnostics(&mut self) -> Diagnostics {
        self.recovered.hand_over(&mut self.problems);
        DefinitionErrors::keep_first_calls(self.problems.take_errors())
    }

    fn structural_traits(&mut self) -> StructuralTraits<'_> {
        StructuralTraits::new(
            &self.tables.bindings,
            &mut self.tables.structural_path_claims,
            &mut self.problems,
        )
    }

    fn check_documented_terms(&mut self, module: ModuleId, since: NotesCheckpoint) {
        for undefined in self.documented_terms(module, since).undefined() {
            self.problems.report(undefined);
        }
    }

    fn documented_terms(
        &mut self,
        module: ModuleId,
        since: NotesCheckpoint,
    ) -> DocumentedTerms<'_> {
        let noted = self.noted_terms(module, since);
        DocumentedTerms::new(self.bindings(), &self.duplicate_definitions, noted)
    }

    fn bindings(&self) -> Bindings<'_> {
        Bindings::new(&self.tables.table, &self.tables.bindings, self.phase)
    }

    fn noted_terms(&mut self, module: ModuleId, since: NotesCheckpoint) -> NotedTerms {
        let is_prelude = ModuleSources::is_prelude(self.modules.get(module).path());
        if is_prelude || self.tables.module_notes.log().checkpoint() == since {
            return NotedTerms::new(module, Vec::new());
        }
        let Some(notes) = self.docstring_notes() else {
            return NotedTerms::new(module, Vec::new());
        };
        let terms = notes
            .keys()
            .into_iter()
            .flat_map(|key| self.tables.module_notes.added_since(since, module, key))
            .collect::<Vec<Form>>()
            .into_iter()
            .filter_map(|note| self.noted_term(notes.noted_term(), note))
            .collect();
        NotedTerms::new(module, terms)
    }

    fn docstring_notes(&mut self) -> Option<DocstringNotes> {
        let notes_module = NotesModule::new(&self.modules, self.bindings()).find()?;
        let key = self.exported_value(notes_module, DocstringNotes::DOCSTRINGS_KEY)?;
        let documented_terms_key =
            self.exported_value(notes_module, DocstringNotes::DOCUMENTED_TERMS_KEY)?;
        let noted_term = self.exported_value(notes_module, DocstringNotes::NOTED_TERM)?;
        DocstringNotes::of(&key, &documented_terms_key, noted_term)
    }

    fn exported_value(&mut self, module: ModuleId, name: &str) -> Option<Value> {
        let binding = self.modules.get(module).exported(name, Namespace::Value)?;
        let span = self.tables.bindings.get(binding).span()?;
        self.evaluate_global(binding, span).ok()
    }

    fn noted_term(&mut self, accessor: &Value, note: Form) -> Option<NotedTerm> {
        let span = note.span();
        let steps = self.form_budgets.current().steps();
        let runtime = self.macro_code.runtime();
        let run = MacroRun::new(self, span, steps);
        let term = runtime.call(accessor, vec![Value::Form(note)], run).ok()?;
        NotedTerm::written_as(term.as_form()?)
    }

    fn take_modules(&mut self) -> Vec<CoreModule> {
        self.tables
            .order
            .iter()
            .filter_map(|id| self.tables.expanded.remove(id))
            .collect()
    }
}
