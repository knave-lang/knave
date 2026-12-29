use std::path::PathBuf;

use super::{PreludeDefinitions, PreludeState};
use crate::core::ModulePath;
use crate::expand::{Expander, FixtureRuntime};
use crate::modules::{ModuleRecord, ModuleSources};
use crate::scope::ImportedCounts;
use crate::source::{SourceId, SourceMap};

pub(super) struct UserProgram {
    name: &'static str,
    text: &'static str,
}

impl UserProgram {
    pub(super) const GARBLED_STATE: &[u8] = &[1, 2, 3];
    pub(super) const MACROS_AND_NAMES: Self = Self {
        name: "user",
        text: "\
(defmacro define-caller (name function argument)
  (template (def (unquote name) (fn () ((unquote function) (unquote argument))))))
(def map (fn (x) (+ x 1)))
(define-caller call-it map 3)
(defn main () (println \"{}\" (call-it)))",
    };
    pub(super) const EMPTY: Self = Self {
        name: "user",
        text: "",
    };

    pub(super) fn built_entry(&self) -> String {
        let (mut sources, entry) = self.sources();
        self.entry_module(
            Expander::new(&mut sources, Self::module_sources(), &FixtureRuntime),
            entry,
        )
    }

    pub(super) fn loaded_entry(&self) -> String {
        let mut sources = SourceMap::default();
        let (expander, entry) = Self::expander_over_entry(&mut sources, self.name, self.text);
        self.entry_module(expander, entry)
    }

    pub(super) fn sources(&self) -> (SourceMap, SourceId) {
        let mut sources = SourceMap::default();
        let entry = self.add_to(&mut sources);
        (sources, entry)
    }

    pub(super) fn add_to(&self, sources: &mut SourceMap) -> SourceId {
        sources.add(self.name, self.text)
    }

    pub(super) fn entry_module(&self, expander: Expander<'_>, entry: SourceId) -> String {
        let program = expander
            .expand(ModulePath::new(self.name), entry)
            .unwrap_or_else(|_| panic!("the user program expands"));
        format!("{:?}", program.entry_module())
    }

    pub(super) fn decodes_no_prelude_note(&self) -> bool {
        let mut sources = SourceMap::default();
        let expander = Self::expander_with_loaded_entry(&mut sources, self.name, self.text);
        expander.tables.module_notes.decoded_no_saved_note()
    }

    pub(super) fn installed_paths(&self) -> Vec<(ModulePath, Option<ModulePath>)> {
        let mut sources = SourceMap::default();
        let expander = Self::expander_with_loaded_entry(&mut sources, self.name, self.text);
        let registry = &expander.modules;
        registry
            .records()
            .map(|record| {
                let found = registry.find(record.path());
                let found_path = found.map(|id| registry.get(id).path().clone());
                (record.path().clone(), found_path)
            })
            .collect()
    }

    pub(super) fn imported_prelude(&self) -> ImportedCounts {
        let mut sources = SourceMap::default();
        let expander = Self::expander_with_loaded_entry(&mut sources, self.name, self.text);
        expander.tables.table.imported_prelude_counts()
    }

    pub(super) fn expander_with_loaded_entry<'s>(
        sources: &'s mut SourceMap,
        name: &'static str,
        text: &str,
    ) -> Expander<'s> {
        let (mut expander, entry) = Self::expander_over_entry(sources, name, text);
        expander.load_source_module(ModulePath::new(name), &[entry]);
        expander
    }

    pub(super) fn expander_over_entry<'s>(
        sources: &'s mut SourceMap,
        name: &'static str,
        text: &str,
    ) -> (Expander<'s>, SourceId) {
        let entry = sources.add(name, text);
        let expander = Expander::new(sources, Self::module_sources(), &FixtureRuntime)
            .with_prelude(Self::loaded_state());
        (expander, entry)
    }

    pub(super) fn loaded_state() -> PreludeState {
        PreludeState::load(PreludeState::build(&FixtureRuntime).save().leak())
            .expect("the saved prelude loads")
    }

    pub(super) fn records(state: &PreludeState) -> impl Iterator<Item = &ModuleRecord> {
        let PreludeDefinitions::Loaded(tables) = &state.definitions else {
            panic!("only a loaded prelude state holds its records")
        };
        tables.modules.records()
    }

    pub(super) fn module_sources() -> ModuleSources {
        ModuleSources::new(PathBuf::new(), PathBuf::new())
    }
}
