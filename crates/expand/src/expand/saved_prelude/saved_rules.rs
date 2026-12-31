use super::super::saved_values::{SavedValues, ValueTables};
use super::entry_source::EntrySource;
use super::lone_prelude_module::LonePreludeModule;
use super::reached_rules::ReachedRules;
use super::rule_entries::RuleEntries;
use super::rule_global::RuleGlobal;
use crate::core::{BindingId, CoreModule};
use crate::modules::{EmbeddedSourceList, PreludeSourceFiles};
use crate::scope::ScopeSupply;
use crate::source::{SourceMap, SourceNumbering};

#[derive(serde::Serialize)]
pub(super) struct RuleTables {
    entries: RuleEntries,
    scopes: ScopeSupply,
    sources: EmbeddedSourceList,
    globals: ValueTables,
}

#[derive(serde::Deserialize)]
#[serde(bound(deserialize = "'de: 'static"))]
pub struct SavedRules {
    entries: RuleEntries,
    scopes: ScopeSupply,
    sources: PreludeSourceFiles,
    globals: SavedValues<RuleGlobal>,
}

impl RuleTables {
    pub(super) fn of(lint: &LonePreludeModule) -> Self {
        let tables = lint.tables();
        let entries = RuleEntries::exported_by(lint.core_module(), &tables.bindings);
        let globals = ReachedRules::from_entries(entries, tables)
            .unwrap_or_else(|undefined| panic!("{}", undefined.message(lint.sources())));
        Self {
            entries,
            sources: Self::sources(tables.expanded.values()),
            globals: ValueTables::of(globals),
            scopes: tables.scopes.supply(),
        }
    }

    fn sources<'m>(modules: impl Iterator<Item = &'m CoreModule>) -> EmbeddedSourceList {
        let mut embedded: Vec<&CoreModule> =
            modules.filter(|module| module.is_embedded()).collect();
        embedded.sort_by_key(|module| module.id.index());
        EmbeddedSourceList::of(embedded.iter().map(|module| module.path.as_str()))
    }
}

impl SavedRules {
    pub fn entries(&self) -> RuleEntries {
        self.entries
    }

    pub fn scopes_mut(&mut self) -> &mut ScopeSupply {
        &mut self.scopes
    }

    pub fn global(&self, binding: BindingId) -> Option<RuleGlobal> {
        self.globals.value_of(binding)
    }

    pub fn sources(&self) -> SourceMap {
        let mut sources = SourceMap::from(SourceNumbering::set_apart());
        EntrySource::add_to(&mut sources);
        sources.add_embedded(Box::new(self.sources));
        sources
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::super::SavedPrelude;
    use super::{LonePreludeModule, RuleGlobal, RuleTables, SavedRules};
    use crate::core::{BindingId, ModulePath};
    use crate::expand::FixtureRuntime;
    use crate::modules::{EmbeddedModules, ModuleSources};
    use crate::source::{SourceId, SourceMap};

    struct SavedRulesFixture;

    impl SavedRulesFixture {
        const BROKEN: &str = "../knave/tests/fixtures/expand/broken_lint_rules";

        fn load() -> SavedRules {
            SavedPrelude::rules(SavedPrelude::build(&FixtureRuntime).leak())
                .expect("the saved lint rules load")
        }

        fn source_names() -> Vec<String> {
            Self::names_in(&Self::load().sources())
        }

        fn names_in(sources: &SourceMap) -> Vec<String> {
            (0..sources.next_id().index())
                .map(|index| sources.file(SourceId::new(index)).name().to_string())
                .collect()
        }

        fn broken_rules() -> LonePreludeModule {
            let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(Self::BROKEN);
            let module_sources = ModuleSources::new(root, PathBuf::new());
            LonePreludeModule::expanded_from(
                module_sources,
                &ModulePath::new("undefined-read"),
                &FixtureRuntime,
            )
        }
    }

    #[test]
    fn each_saved_entry_is_a_definition_located_in_the_lint_module() {
        let rules = SavedRulesFixture::load();
        let sources = rules.sources();
        for entry in rules.entries().bindings() {
            let Some(RuleGlobal::Definition(definition)) = rules.global(entry) else {
                panic!("an entry of the lint rules is a definition");
            };
            let location = sources.locations().named(definition.span());
            assert!(location.starts_with("prelude/lint.knv:"), "{location}");
        }
    }

    #[test]
    fn the_saved_sources_are_those_the_lint_module_expanded_from() {
        let lint =
            LonePreludeModule::expanded(&ModulePath::new(EmbeddedModules::LINT), &FixtureRuntime);
        let expanded = SavedRulesFixture::names_in(lint.sources());
        assert_eq!(SavedRulesFixture::source_names(), expanded);
    }

    #[test]
    #[should_panic(
        expected = "undefined-read.knv:20:21: a lint rule reads `total`, which has no definition"
    )]
    fn a_rule_that_reads_a_name_without_a_definition_stops_the_build_where_it_reads_it() {
        RuleTables::of(&SavedRulesFixture::broken_rules());
    }

    #[test]
    fn a_binding_that_no_rule_reads_is_not_saved() {
        let unread = BindingId::from_index(u32::MAX);
        assert!(SavedRulesFixture::load().global(unread).is_none());
    }
}
