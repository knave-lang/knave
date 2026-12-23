use rustc_hash::FxHashSet;

use super::definition_key::DefinitionKey;
use super::export_use::ExportUse;
use super::project_files::ProjectFiles;
use super::reference_graph::ReferenceGraph;
use super::test_only_exports::TestOnlyExports;
use crate::source::SourceId;

#[derive(Default)]
pub struct ExportReaders {
    graph: ReferenceGraph<DefinitionKey, SourceId>,
    tests: FxHashSet<DefinitionKey>,
    used_unseen: FxHashSet<DefinitionKey>,
    exported: FxHashSet<DefinitionKey>,
}

impl ExportReaders {
    pub fn add_definition(
        &mut self,
        definition: DefinitionKey,
        home: SourceId,
        reads: Vec<DefinitionKey>,
    ) {
        self.graph.add(definition, home, reads);
    }

    pub fn add_tests(&mut self, tests: impl IntoIterator<Item = DefinitionKey>) {
        self.tests.extend(tests);
    }

    pub fn add_used_unseen(&mut self, used: impl IntoIterator<Item = DefinitionKey>) {
        self.used_unseen.extend(used);
    }

    pub fn add_export(&mut self, export: DefinitionKey) {
        self.exported.insert(export);
    }

    pub fn into_test_only(self, files: &ProjectFiles) -> TestOnlyExports<'_> {
        let other_code = self.reached_by_other_code();
        let uses = self
            .exported
            .iter()
            .filter(|export| self.only_tests_read(export, &other_code))
            .map(|export| {
                let used = if other_code.contains(export) {
                    ExportUse::ItsModuleAndTests
                } else {
                    ExportUse::TestsAlone
                };
                (export.clone(), used)
            })
            .collect();
        TestOnlyExports::new(files, uses)
    }

    fn reached_by_other_code(&self) -> FxHashSet<DefinitionKey> {
        let reached_by_tests = self.graph.reached_from(self.tests.iter().cloned());
        let outside_tests = self
            .graph
            .definitions()
            .filter(|definition| !reached_by_tests.contains(*definition));
        let roots = outside_tests.chain(&self.used_unseen).cloned();
        self.graph.reached_around(&self.tests, roots)
    }

    fn only_tests_read(
        &self,
        export: &DefinitionKey,
        other_code: &FxHashSet<DefinitionKey>,
    ) -> bool {
        let mut readers = self.graph.outside_readers(export).peekable();
        !self.used_unseen.contains(export)
            && readers.peek().is_some()
            && readers.all(|reader| !other_code.contains(reader))
    }
}
