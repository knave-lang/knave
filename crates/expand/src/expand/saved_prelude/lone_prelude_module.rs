use std::path::PathBuf;

use rustc_hash::FxHashSet;

use super::super::{Expander, ExpansionTables, MacroCallLookup, MacroRuntime};
use super::entry_source::EntrySource;
use crate::core::{BindingKind, CoreModule, ModuleId, ModulePath};
use crate::diagnostic::{DiagnosticRenderer, Diagnostics};
use crate::modules::ModuleSources;
use crate::project::WrittenEntries;
use crate::reader::Form;
use crate::source::{SourceMap, SourceNumbering, Span};

pub(super) struct LonePreludeModule {
    tables: ExpansionTables,
    module: ModuleId,
    sources: SourceMap,
}

impl LonePreludeModule {
    pub(super) fn expanded(path: &ModulePath, runtime: &dyn MacroRuntime) -> Self {
        let embedded_alone = ModuleSources::new(PathBuf::new(), PathBuf::new());
        Self::expanded_from(embedded_alone, path, runtime)
    }

    pub(super) fn expanded_from(
        module_sources: ModuleSources,
        path: &ModulePath,
        runtime: &dyn MacroRuntime,
    ) -> Self {
        let mut sources = SourceMap::from(SourceNumbering::set_apart());
        let expander = Expander::new(&mut sources, module_sources, runtime);
        match Self::expansion(expander, path) {
            Ok((tables, module)) => Self {
                tables,
                module,
                sources,
            },
            Err(problems) => panic!(
                "{path} expands without problems, but it reports:\n{}",
                DiagnosticRenderer::plain(&sources).render_all(&problems)
            ),
        }
    }

    fn expansion(
        mut expander: Expander<'_>,
        path: &ModulePath,
    ) -> Result<(ExpansionTables, ModuleId), Diagnostics> {
        let entry = EntrySource::add_to(expander.sources);
        let loaded = expander.load_module(path, Span::new(entry, 0..0));
        let mut problems = expander.take_diagnostics();
        problems.extend(expander.reports.problems.take_warnings());
        let module = match loaded {
            Ok(module) => module,
            Err(problem) => {
                problems.push(problem);
                return Err(problems);
            }
        };
        problems.into_result((std::mem::take(&mut expander.tables), module))
    }

    pub(super) fn sources(&self) -> &SourceMap {
        &self.sources
    }

    pub(super) fn tables(&self) -> &ExpansionTables {
        &self.tables
    }

    pub(super) fn core_module(&self) -> &CoreModule {
        &self.tables.expanded[&self.module]
    }

    pub(super) fn notes(&self, key: &str) -> Vec<Form> {
        self.tables.module_notes.of(self.module, key)
    }

    pub(super) fn macros(&self) -> FxHashSet<String> {
        let bindings = &self.tables.bindings;
        bindings
            .ids()
            .map(|id| bindings.get(id))
            .filter(|binding| binding.kind() == BindingKind::Macro(self.module))
            .map(|binding| binding.name().to_string())
            .collect()
    }

    fn written_call(&self, site: Span) -> Span {
        let call = self.tables.macro_origins.calls.enclosing(site);
        call.map_or(site, |call| call.call_site)
    }
}

impl WrittenEntries for LonePreludeModule {
    fn quoted_call(&self, site: Span) -> String {
        let written = self.written_call(site);
        let text = &self.sources.file(written.source()).text()[written.range()];
        format!("{}: `{text}`", self.sources.locations().named(written))
    }

    fn location(&self, site: Span) -> String {
        self.sources.locations().named(self.written_call(site))
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::LonePreludeModule;
    use crate::core::ModulePath;
    use crate::diagnostic::DiagnosticCode;
    use crate::expand::{Expander, FixtureRuntime};
    use crate::modules::{EmbeddedModules, ModuleSources};
    use crate::project::{LintDefaults, WrittenEntries};
    use crate::source::{SourceMap, Span};

    struct LonePreludeFixture;

    impl LonePreludeFixture {
        const BROKEN: &str = "../knave/tests/fixtures/expand/broken_project_file";
        const FORM_GAP: &str = "\n\n";

        fn lint() -> LonePreludeModule {
            LonePreludeModule::expanded(&ModulePath::new(EmbeddedModules::LINT), &FixtureRuntime)
        }

        fn first_default_lint(module: &LonePreludeModule) -> Span {
            let notes = module.notes(LintDefaults::NOTE);
            let entry = notes.first().expect("prelude/lint states a default");
            entry.as_list().expect("a default is a list")[0].span()
        }

        fn gap_between_forms(module: &LonePreludeModule, inside: Span) -> Span {
            let text = module.sources.file(inside.source()).text();
            let gap = text
                .find(Self::FORM_GAP)
                .expect("the module holds two forms");
            Span::new(inside.source(), gap..gap + Self::FORM_GAP.len())
        }

        fn codes_of(module: &str) -> Vec<DiagnosticCode> {
            let mut sources = SourceMap::default();
            let expander = Expander::new(&mut sources, Self::broken_sources(), &FixtureRuntime);
            let Err(problems) = LonePreludeModule::expansion(expander, &ModulePath::new(module))
            else {
                return Vec::new();
            };
            problems
                .in_source_order()
                .into_iter()
                .filter_map(|problem| problem.code().cloned())
                .collect()
        }

        fn broken_sources() -> ModuleSources {
            let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(Self::BROKEN);
            ModuleSources::new(root, PathBuf::new())
        }
    }

    #[test]
    fn a_quoted_call_shows_the_written_call_at_its_location() {
        let lint = LonePreludeFixture::lint();
        let quoted = lint.quoted_call(LonePreludeFixture::first_default_lint(&lint));
        assert_eq!(
            quoted,
            "prelude/lint.knv:44:1: `(lint-default unused-binding deny)`"
        );
    }

    #[test]
    fn a_location_is_the_start_of_the_written_call() {
        let lint = LonePreludeFixture::lint();
        let location = lint.location(LonePreludeFixture::first_default_lint(&lint));
        assert_eq!(location, "prelude/lint.knv:44:1");
    }

    #[test]
    fn a_quoted_site_outside_a_call_shows_the_site_itself() {
        let lint = LonePreludeFixture::lint();
        let inside = LonePreludeFixture::first_default_lint(&lint);
        let gap = LonePreludeFixture::gap_between_forms(&lint, inside);
        assert!(lint.quoted_call(gap).ends_with(": `\n\n`"));
    }

    #[test]
    fn a_lone_prelude_module_with_an_error_fails() {
        let codes = LonePreludeFixture::codes_of("project-file");
        assert_eq!(codes, [DiagnosticCode::UNBOUND_NAME]);
    }

    #[test]
    #[should_panic(expected = "--> project-file.knv:1:2")]
    fn a_lone_prelude_module_with_an_error_stops_the_build_at_its_source_position() {
        let path = ModulePath::new("project-file");
        LonePreludeModule::expanded_from(
            LonePreludeFixture::broken_sources(),
            &path,
            &FixtureRuntime,
        );
    }

    #[test]
    fn a_lone_prelude_module_that_cannot_load_fails() {
        let codes = LonePreludeFixture::codes_of("absent");
        assert_eq!(codes, [DiagnosticCode::UNKNOWN_MODULE]);
    }
}
