use super::super::saved_values::{SavedValues, ValueTables};
use super::lone_prelude_module::LonePreludeModule;
use super::reached_rules::ReachedRules;
use super::rule_entries::RuleEntries;
use super::rule_global::RuleGlobal;
use crate::core::{BindingId, CoreModule};
use crate::modules::{PreludeSourceFiles, PreludeSourceTables};
use crate::scope::ScopeSupply;
use crate::source::SourceMap;

#[derive(serde::Serialize)]
pub(super) struct RuleTables {
    entries: RuleEntries,
    scopes: ScopeSupply,
    sources: PreludeSourceTables,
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
    pub(super) fn of(lint: LonePreludeModule) -> Self {
        let (tables, lint) = lint.into_tables();
        let entries = RuleEntries::exported_by(&tables.expanded[&lint], &tables.bindings);
        Self {
            entries,
            sources: Self::sources(tables.expanded.values()),
            globals: ValueTables::of(ReachedRules::from_entries(entries, &tables)),
            scopes: tables.scopes.into_supply(),
        }
    }

    fn sources<'m>(modules: impl Iterator<Item = &'m CoreModule>) -> PreludeSourceTables {
        let mut embedded: Vec<&CoreModule> =
            modules.filter(|module| module.is_embedded()).collect();
        embedded.sort_by_key(|module| module.id.index());
        PreludeSourceTables::of(embedded.iter().map(|module| module.path.as_str()))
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
        let mut sources = SourceMap::default();
        LonePreludeModule::add_entry(&mut sources);
        sources.add_embedded(Box::new(self.sources));
        sources
    }
}

#[cfg(test)]
mod tests {
    use super::super::SavedPrelude;
    use super::{LonePreludeModule, RuleGlobal, SavedRules};
    use crate::core::{BindingId, ModulePath};
    use crate::modules::EmbeddedModules;

    struct SavedRulesFixture;

    impl SavedRulesFixture {
        fn load() -> SavedRules {
            SavedPrelude::rules(SavedPrelude::build().leak()).expect("the saved lint rules load")
        }

        fn source_names() -> Vec<String> {
            LonePreludeModule::names_in(&Self::load().sources())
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
            let location = sources.location(definition.span());
            assert!(location.starts_with("prelude/lint.knv:"), "{location}");
        }
    }

    #[test]
    fn the_saved_sources_are_those_the_lint_module_expanded_from() {
        let lint = LonePreludeModule::expanded(&ModulePath::new(EmbeddedModules::LINT));
        let expanded = lint.source_names();
        assert_eq!(SavedRulesFixture::source_names(), expanded);
    }

    #[test]
    fn a_binding_that_no_rule_reads_is_not_saved() {
        let unread = BindingId::from_index(u32::MAX);
        assert!(SavedRulesFixture::load().global(unread).is_none());
    }
}
