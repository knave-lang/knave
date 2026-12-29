use std::path::PathBuf;

use crate::core::{BindingId, CoreModule, ModulePath, TextOrigin};
use crate::expand::{Expander, PreludeState, Program};
use crate::language::Language;
use crate::modules::ModuleSources;
use crate::run::MacroInterpreter;
use crate::scope::Scope;
use crate::source::SourceMap;
use crate::types::{
    CheckRun, DefinitionGraph, DroppedInlineSchemes, LearnedFacts, RunRules, TypedProgram,
};

pub struct TypedSource {
    program: Program,
}

impl TypedSource {
    const MODULE: &str = "fixture";

    pub fn expand(text: &str) -> Self {
        let mut sources = SourceMap::default();
        let entry = sources.add(Self::file_name(), text);
        let module_sources = ModuleSources::new(PathBuf::from("."), PathBuf::from("."));
        let program = Expander::new(&mut sources, module_sources, &MacroInterpreter)
            .expand(ModulePath::new(Self::MODULE), entry)
            .expect("the source expands");
        Self { program }
    }

    pub fn expand_on_a_loaded_prelude(text: &str) -> Self {
        let state = PreludeState::load(PreludeState::build(&MacroInterpreter).save().leak())
            .expect("the saved prelude loads");
        let mut sources = SourceMap::default();
        let entry = sources.add(Self::file_name(), text);
        let module_sources = ModuleSources::new(PathBuf::from("."), PathBuf::from("."));
        let program = Expander::new(&mut sources, module_sources, &MacroInterpreter)
            .with_prelude(state)
            .expand(ModulePath::new(Self::MODULE), entry)
            .expect("the source expands");
        Self { program }
    }

    pub fn enter_at(&mut self, name: &str) {
        let program = &self.program;
        let entry = program
            .entry_module()
            .definitions()
            .map(|(binding, _)| binding)
            .find(|binding| program.bindings.get(*binding).name() == name);
        self.program.entry.function = entry;
    }

    pub fn move_entry_to(&mut self, path: ModulePath) {
        self.entry_module_mut().path = path;
    }

    pub fn embed_entry(&mut self) {
        self.entry_module_mut().origin = TextOrigin::Embedded;
    }

    fn entry_module_mut(&mut self) -> &mut CoreModule {
        let entry = self.program.entry.module;
        self.program
            .modules
            .iter_mut()
            .find(|module| module.id == entry)
            .expect("the entry module is expanded")
    }

    pub fn detach_entry(&mut self) {
        self.program.entry.module = self.program.modules[0].id;
    }

    pub fn check_also(&mut self, binding: BindingId) {
        self.program.check_also(binding);
    }

    pub fn fresh_scope(&mut self) -> Scope {
        self.program.scopes.fresh()
    }

    pub fn program(&self) -> &Program {
        &self.program
    }

    pub fn binding_named(&self, name: &str) -> BindingId {
        let bindings = &self.program.bindings;
        (bindings.ids())
            .find(|binding| bindings.get(*binding).name() == name)
            .expect("the program binds the name")
    }

    pub fn typed(&self) -> TypedProgram {
        self.check(&DefinitionGraph::of(&self.program))
    }

    pub fn check(&self, graph: &DefinitionGraph) -> TypedProgram {
        CheckRun::new(&self.program, graph, RunRules::default())
            .check::<DroppedInlineSchemes>(&LearnedFacts::default())
            .map_err(|refused| refused.diagnostics)
            .expect("the source checks")
            .program
    }

    fn file_name() -> String {
        format!("{}.{}", Self::MODULE, Language::EXTENSION)
    }
}
