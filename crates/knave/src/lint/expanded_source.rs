use std::path::PathBuf;

use super::binder_origins::BinderOrigins;
use super::bound_names::BoundNames;
use super::linter::Linter;
use super::read_back::ReadBack;
use super::read_back_definition::ReadBackDefinition;
use super::rule_program::RuleProgram;
use crate::core::ModulePath;
use crate::diagnostic::Diagnostic;
use crate::expand::{Expander, Program};
use crate::interpret::StepBudget;
use crate::modules::ModuleSources;
use crate::reader::Form;
use crate::run::MacroInterpreter;
use crate::scope::ScopeSupply;
use crate::source::{SourceId, SourceMap, Span};

pub struct ExpandedSource {
    sources: SourceMap,
    program: Program,
    entry: SourceId,
}

impl ExpandedSource {
    const MODULE: &str = "fixture";
    const GENERATED_SOURCE: &str = "<fixture>";

    pub fn expand(text: &str) -> Self {
        Self::expand_named(Self::MODULE, text)
    }

    pub fn expand_generated(text: &str) -> Self {
        Self::expand_named(Self::GENERATED_SOURCE, text)
    }

    fn expand_named(source_name: &str, text: &str) -> Self {
        let mut sources = SourceMap::default();
        let entry = sources.add(source_name, text);
        let module_sources = ModuleSources::new(PathBuf::from("."), PathBuf::from("."));
        let program = Expander::new(&mut sources, module_sources, &MacroInterpreter)
            .expand(ModulePath::new(Self::MODULE), entry)
            .expect("the source expands");
        Self {
            sources,
            program,
            entry,
        }
    }

    pub fn program(&self) -> &Program {
        &self.program
    }

    pub fn sources(&self) -> &SourceMap {
        &self.sources
    }

    pub fn span_of(&self, text: &str) -> Span {
        let start = self
            .sources
            .file(self.entry)
            .text()
            .rfind(text)
            .expect("the source holds the text");
        Span::new(self.entry, start..start + text.len())
    }

    pub fn is_in_entry(&self, span: Span) -> bool {
        span.source() == self.entry
    }

    pub fn supply(&mut self) -> &mut ScopeSupply {
        &mut self.program.scopes
    }

    pub fn read_back(&mut self, name: &str) -> String {
        self.read_back_named(name).0.form.to_string()
    }

    pub fn read_back_named(&mut self, name: &str) -> (ReadBackDefinition, BoundNames) {
        let arena = &self.program.bindings;
        let origins = BinderOrigins::new(arena, self.program.macro_calls.origins.as_ref());
        let mut read_back = ReadBack::new(arena, origins, &mut self.program.scopes);
        let definition = read_back
            .definitions(self.program.modules.iter())
            .into_iter()
            .find(|definition| definition.name.as_ref() == name)
            .expect("the source defines the name");
        (definition, read_back.into_names())
    }

    pub fn table_rows(&mut self, name: &str) -> Vec<String> {
        let (definition, _) = self.read_back_named(name);
        let rows = definition.table.into_entries();
        rows.iter().map(Self::row_text).collect()
    }

    fn row_text(row: &Form) -> String {
        let parts = row.as_list().expect("each row is a list");
        format!(
            "{} {} {} {} {}",
            parts[0], parts[1], parts[2], parts[3], parts[4]
        )
    }

    pub fn warning_titles(&self) -> Vec<String> {
        self.warning_titles_within(StepBudget::DEFAULT_LIMIT)
    }

    pub fn warning_titles_within(&self, step_limit: u64) -> Vec<String> {
        self.warnings_within(step_limit)
            .iter()
            .map(|warning| warning.title().to_string())
            .collect()
    }

    pub fn warning_codes_within(&self, step_limit: u64) -> Vec<String> {
        self.warnings_within(step_limit)
            .iter()
            .filter_map(|warning| Some(warning.code()?.as_str().to_string()))
            .collect()
    }

    fn warnings_within(&self, step_limit: u64) -> Vec<Diagnostic> {
        let mut rules = RuleProgram::of_built_prelude();
        Linter::new(&self.program, &self.sources)
            .with_step_limit(step_limit)
            .lint(&mut rules)
            .expect("the lint rules run")
            .in_source_order()
            .into_iter()
            .cloned()
            .collect()
    }
}
