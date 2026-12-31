use std::fmt;
use std::path::PathBuf;

use super::origin_tables::OriginTables;
use super::saved_definitions::{SavedDefinitions, SavedTables};
use super::saved_notes::{NoteTables, SavedNotes};
use super::saved_origins::SavedOrigins;
use super::saved_values::{SavedCompileTimeValues, SavedValues, ValueTables};
use super::{Expander, ExpansionTables, MacroRuntime};
use crate::core::{BindingTables, SavedBindings};
use crate::core::{ModuleId, ModulePath};
use crate::diagnostic::DiagnosticRenderer;
use crate::interpret::{Closure, Value};
use crate::modules::ReservedModulePaths;
use crate::modules::{BuiltPreludeRecords, ModuleSources, PreludeRecords, PreludeSourceFiles};
use crate::reader::Form;
use crate::scope::{NameTables, SavedNames};
use crate::source::{SourceId, SourceMap, Span};

#[derive(Default)]
pub struct UninstalledPrelude {
    state: Option<PreludeState>,
}

impl UninstalledPrelude {
    pub(super) fn new(state: PreludeState) -> Self {
        Self { state: Some(state) }
    }

    pub(super) fn install_into(expander: &mut Expander<'_>) {
        if let Some(state) = expander.uninstalled_prelude.state.take() {
            state.install(expander);
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(bound(deserialize = "'de: 'static"))]
pub struct PreludeState {
    first_source: SourceId,
    prelude: ModuleId,
    tables: ExpansionTables,
    #[serde(skip)]
    definitions: PreludeDefinitions,
}

enum PreludeDefinitions {
    Built(BuiltTables),
    Loaded(LoadedTables),
}

#[derive(serde::Serialize)]
struct BuiltTables {
    modules: BuiltPreludeRecords,
    bindings: BindingTables,
    names: NameTables,
    origins: OriginTables,
    definitions: SavedTables,
    macros: ValueTables,
    globals: ValueTables,
    notes: NoteTables,
}

#[derive(Default, serde::Deserialize)]
#[serde(bound(deserialize = "'de: 'static"))]
struct LoadedTables {
    modules: PreludeRecords,
    bindings: SavedBindings,
    names: SavedNames,
    origins: SavedOrigins,
    definitions: SavedDefinitions,
    macros: SavedValues<Closure>,
    globals: SavedValues<Value>,
    notes: SavedNotes,
}

impl Default for PreludeDefinitions {
    fn default() -> Self {
        Self::Loaded(LoadedTables::default())
    }
}

#[derive(Debug)]
pub struct UnreadablePrelude(pub(super) postcard::Error);

impl fmt::Display for UnreadablePrelude {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the saved prelude state is unreadable: {}",
            self.0
        )
    }
}

impl PreludeState {
    const PLACEHOLDER_ENTRY: &str = "saved-prelude-entry";

    pub fn build(runtime: &dyn MacroRuntime) -> Self {
        let mut sources = SourceMap::default();
        let entry = sources.add(Self::PLACEHOLDER_ENTRY, "");
        let module_sources = ModuleSources::new(PathBuf::new(), PathBuf::new());
        Expander::new(&mut sources, module_sources, runtime).capture_prelude(entry)
    }

    #[cfg(test)]
    pub(super) fn installed_tables(self) -> ExpansionTables {
        let PreludeDefinitions::Loaded(loaded) = self.definitions else {
            panic!("only a loaded prelude state installs")
        };
        let mut tables = self.tables;
        tables.bindings.adopt_saved(loaded.bindings);
        tables.table.adopt_saved(loaded.names);
        tables
    }

    #[cfg(test)]
    pub(super) fn installed_bindings(self) -> crate::core::BindingArena {
        self.installed_tables().bindings
    }

    #[cfg(test)]
    pub(super) fn tables(&self) -> &ExpansionTables {
        &self.tables
    }

    pub fn save(&self) -> Vec<u8> {
        let PreludeDefinitions::Built(tables) = &self.definitions else {
            panic!("only a built prelude state saves")
        };
        postcard::to_allocvec(&(self, tables)).expect("every saved table serializes")
    }

    pub fn load(bytes: &'static [u8]) -> Result<Self, UnreadablePrelude> {
        let (state, tables): (Self, LoadedTables) =
            postcard::from_bytes(bytes).map_err(UnreadablePrelude)?;
        Ok(Self {
            definitions: PreludeDefinitions::Loaded(tables),
            ..state
        })
    }

    pub fn module_note(&self, path: &ModulePath, key: &str) -> Option<&[Form]> {
        let PreludeDefinitions::Loaded(tables) = &self.definitions else {
            panic!("only a loaded prelude state holds readable notes")
        };
        let module = tables.modules.index(self.prelude).find(path)?;
        tables.notes.of(module, key).map(Vec::as_slice)
    }

    fn install(self, expander: &mut Expander<'_>) {
        let PreludeDefinitions::Loaded(tables) = self.definitions else {
            panic!("a built prelude state installs only after a save and a load")
        };
        expander.add_prelude_sources(self.first_source, tables.modules.source_files());
        tables.modules.install_into(&mut expander.modules);
        expander.saved_definitions = tables.definitions;
        let saved_values = SavedCompileTimeValues::new(tables.macros, tables.globals);
        expander.macro_code.adopt(saved_values);
        expander.tables = self.tables;
        expander.tables.module_notes.adopt(tables.notes);
        expander.tables.bindings.adopt_saved(tables.bindings);
        expander.tables.table.adopt_saved(tables.names);
        expander.tables.macro_origins = tables.origins.into_macro_origins();
        expander.tables.restore_lowered_globals();
    }
}

impl Expander<'_> {
    fn capture_prelude(mut self, entry: SourceId) -> PreludeState {
        let placeholder =
            self.register_source_module(ModulePath::new(PreludeState::PLACEHOLDER_ENTRY));
        let first_source = self.sources.next_id();
        let first_scope = self.tables.scopes.next_scope();
        let prelude = self
            .load_module(
                &ModulePath::new(ReservedModulePaths::PRELUDE),
                Span::new(entry, 0..0),
            )
            .expect("the prelude loads");
        self.assert_no_problems();
        self.tables.forget_locals();
        self.tables.save_lowered_globals();
        let saved_tables = self.tables.save_definitions();
        let macro_tables = ValueTables::of(self.tables.macros.take_ready());
        let global_tables = ValueTables::of(self.tables.globals.take_values());
        let binding_tables = self.tables.bindings.take_saved();
        let prelude_scopes = first_scope..self.tables.scopes.next_scope();
        let name_tables = self.tables.table.take_saved(prelude_scopes);
        let origin_tables =
            OriginTables::of_own_layers(std::mem::take(&mut self.tables.macro_origins));
        let note_tables = self.tables.module_notes.take_saved();
        let records = self.modules.into_records_after(placeholder);
        let modules = BuiltPreludeRecords::of(records);
        PreludeState {
            first_source,
            prelude,
            tables: self.tables,
            definitions: PreludeDefinitions::Built(BuiltTables {
                modules,
                bindings: binding_tables,
                names: name_tables,
                origins: origin_tables,
                definitions: saved_tables,
                macros: macro_tables,
                globals: global_tables,
                notes: note_tables,
            }),
        }
    }

    fn assert_no_problems(&mut self) {
        let mut problems = self.take_diagnostics();
        problems.extend(self.reports.problems.take_warnings());
        assert!(
            problems.is_empty(),
            "the prelude expands without problems, but it reports:\n{}",
            DiagnosticRenderer::plain(self.sources).render_all(&problems)
        );
    }

    fn add_prelude_sources(&mut self, first_source: SourceId, files: PreludeSourceFiles) {
        if self.holds_prelude_sources(first_source, &files) {
            return;
        }
        assert_eq!(
            self.sources.next_id(),
            first_source,
            "the entry is the only source before the prelude"
        );
        self.sources.add_embedded(Box::new(files));
    }

    fn holds_prelude_sources(&self, first_source: SourceId, files: &PreludeSourceFiles) -> bool {
        if self.sources.next_id().index() <= first_source.index() {
            return false;
        }
        self.sources.file(first_source).name() == files.first_name()
    }
}

#[cfg(test)]
mod prelude_pages;

#[cfg(test)]
mod user_program;

#[cfg(test)]
mod tests {
    use super::user_program::UserProgram;
    use super::*;
    use crate::core::{BindingKind, CoreModule};
    use crate::expand::FixtureRuntime;
    use crate::language::Language;
    use crate::modules::EmbeddedModules;
    use crate::scope::ImportedCounts;

    #[test]
    fn an_empty_program_imports_the_saved_prelude_and_decodes_none_of_its_names() {
        let counts = ImportedCounts {
            tables: 1,
            modules: 1,
            decoded_names: 0,
        };
        assert_eq!(UserProgram::EMPTY.imported_prelude(), counts);
    }

    #[test]
    fn a_loaded_state_borrows_each_module_path_from_its_bytes() {
        let bytes: &'static [u8] = PreludeState::build(&FixtureRuntime).save().leak();
        let state = PreludeState::load(bytes).expect("the saved prelude loads");
        let saved = bytes.as_ptr_range();
        for record in UserProgram::records(&state) {
            let path = record.path().as_str();
            assert!(saved.contains(&path.as_ptr()), "{path} is a copy");
        }
    }

    #[test]
    fn an_installed_prelude_source_borrows_its_embedded_text() {
        let program = UserProgram::EMPTY;
        let (mut sources, entry) = program.sources();
        let expander = Expander::new(&mut sources, UserProgram::module_sources(), &FixtureRuntime)
            .with_prelude(UserProgram::loaded_state());
        program.entry_module(expander, entry);
        let first_prelude_source = SourceId::new(entry.index() + 1);
        let file = sources.file(first_prelude_source);
        let extension = format!(".{}", Language::EXTENSION);
        let path = file
            .name()
            .strip_suffix(&extension)
            .expect("a prelude file");
        let embedded = EmbeddedModules::text(&ModulePath::new(path)).expect("an embedded module");
        assert_eq!(file.text().as_ptr(), embedded.as_ptr());
    }

    #[test]
    fn each_installed_module_is_found_by_its_path() {
        let installed = UserProgram::EMPTY.installed_paths();
        assert!(installed.len() > 1, "the prelude installs its modules");
        for (path, found) in installed {
            assert_eq!(found.as_ref(), Some(&path));
        }
    }

    #[test]
    fn each_loaded_module_is_embedded() {
        let bytes: &'static [u8] = PreludeState::build(&FixtureRuntime).save().leak();
        let state = PreludeState::load(bytes).expect("the saved prelude loads");
        let modules = state.installed_tables().expanded;
        assert!(!modules.is_empty(), "the prelude saves its modules");
        assert!(modules.values().all(CoreModule::is_embedded));
    }

    #[test]
    fn an_empty_program_decodes_no_prelude_note() {
        assert!(UserProgram::EMPTY.decodes_no_prelude_note());
    }

    #[test]
    fn user_ids_continue_after_a_loaded_prelude() {
        let program = UserProgram::MACROS_AND_NAMES;
        assert_eq!(program.loaded_entry(), program.built_entry());
    }

    #[test]
    #[should_panic(expected = "installs only after a save and a load")]
    fn a_built_state_does_not_install() {
        let (mut sources, entry) = UserProgram::EMPTY.sources();
        let expander = Expander::new(&mut sources, UserProgram::module_sources(), &FixtureRuntime)
            .with_prelude(PreludeState::build(&FixtureRuntime));
        UserProgram::EMPTY.entry_module(expander, entry);
    }

    #[test]
    #[should_panic(expected = "only a built prelude state saves")]
    fn a_loaded_state_does_not_save() {
        UserProgram::loaded_state().save();
    }

    #[test]
    fn a_saved_state_resolves_no_prelude_local() {
        let tables = UserProgram::loaded_state().installed_tables();
        let mut locals = tables
            .bindings
            .ids()
            .filter(|binding| matches!(tables.bindings.get(*binding).kind(), BindingKind::Local));
        let local = locals.next().expect("the prelude binds locals");
        assert!(!tables.table.holds(local));
    }

    #[test]
    fn a_loaded_state_decodes_a_binding_only_when_it_is_read() {
        let bindings = UserProgram::loaded_state().installed_bindings();
        let mut ids = bindings.ids();
        let (first, second) = (
            ids.next().expect("a binding"),
            ids.next().expect("a binding"),
        );
        assert!(!bindings.is_decoded(first));
        bindings.get(first);
        assert!(bindings.is_decoded(first));
        assert!(!bindings.is_decoded(second));
    }

    #[test]
    fn a_cloned_arena_shares_the_decoded_prelude_bindings() {
        let bindings = UserProgram::loaded_state().installed_bindings();
        let first = bindings.ids().next().expect("a binding");
        let copy = bindings.clone();
        copy.get(first);
        assert!(bindings.is_decoded(first));
    }

    #[test]
    fn a_loaded_state_reads_a_note_of_a_prelude_module() {
        let state = UserProgram::loaded_state();
        let module = ModulePath::new(EmbeddedModules::DOCSTRINGS);
        assert!(state.module_note(&module, "docstring-syntax").is_some());
        assert!(state.module_note(&module, "no-such-note").is_none());
    }

    #[test]
    fn a_saved_state_keeps_no_unsaved_note() {
        let state = PreludeState::build(&FixtureRuntime);
        assert!(state.tables().module_notes.holds_no_unsaved_note());
    }

    #[test]
    fn a_saved_state_keeps_its_evaluated_globals_only_in_the_saved_bytes() {
        let state = PreludeState::build(&FixtureRuntime);
        assert!(state.tables().globals.holds_no_value());
    }

    #[test]
    fn a_saved_state_keeps_its_macro_origins_only_in_the_saved_bytes() {
        let state = PreludeState::build(&FixtureRuntime);
        let origins = &state.tables().macro_origins;
        assert!(origins.calls.holds_no_own_origin());
        assert!(origins.introduced.holds_no_own_name());
    }

    #[test]
    fn unreadable_bytes_report_an_unreadable_prelude() {
        let Err(problem) = PreludeState::load(UserProgram::GARBLED_STATE) else {
            panic!("garbled bytes do not load");
        };
        assert!(
            problem
                .to_string()
                .starts_with("the saved prelude state is unreadable: ")
        );
    }

    #[test]
    fn two_saves_of_the_prelude_state_match() {
        let first_save = PreludeState::build(&FixtureRuntime).save();
        let second_save = PreludeState::build(&FixtureRuntime).save();
        assert!(first_save == second_save, "the two saves differ");
    }

    #[test]
    fn a_second_install_into_the_same_sources_reuses_the_prelude_sources() {
        let program = UserProgram::MACROS_AND_NAMES;
        let (mut sources, entry) = program.sources();
        let first = Expander::new(&mut sources, UserProgram::module_sources(), &FixtureRuntime)
            .with_prelude(UserProgram::loaded_state());
        let first_entry = program.entry_module(first, entry);
        let installed = sources.next_id();
        let second = Expander::new(&mut sources, UserProgram::module_sources(), &FixtureRuntime)
            .with_prelude(UserProgram::loaded_state());
        assert_eq!(program.entry_module(second, entry), first_entry);
        assert_eq!(sources.next_id(), installed);
    }

    #[test]
    #[should_panic(expected = "the entry is the only source before the prelude")]
    fn a_source_before_the_entry_stops_the_install() {
        let program = UserProgram::MACROS_AND_NAMES;
        let mut sources = SourceMap::default();
        sources.add("earlier", "");
        let entry = program.add_to(&mut sources);
        let expander = Expander::new(&mut sources, UserProgram::module_sources(), &FixtureRuntime)
            .with_prelude(UserProgram::loaded_state());
        program.entry_module(expander, entry);
    }
}
