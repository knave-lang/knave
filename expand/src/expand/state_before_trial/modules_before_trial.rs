use crate::expand::Expander;
use crate::modules::RegistryMark;

pub(super) struct ModulesBeforeTrial {
    registered: RegistryMark,
    expanded: usize,
}

impl ModulesBeforeTrial {
    pub(super) fn of(expander: &Expander<'_>) -> Self {
        Self {
            registered: RegistryMark::of(&expander.modules),
            expanded: expander.tables.order.len(),
        }
    }

    pub(super) fn restore(self, expander: &mut Expander<'_>) {
        self.registered.restore(&mut expander.modules);
        for module in expander.tables.order.split_off(self.expanded) {
            expander.tables.expanded.remove(&module);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::ModulesBeforeTrial;
    use crate::core::{ModuleId, ModulePath};
    use crate::expand::{Expander, FixtureRuntime};
    use crate::modules::ModuleSources;
    use crate::source::SourceMap;

    struct TrialFixture<'s> {
        expander: Expander<'s>,
    }

    impl<'s> TrialFixture<'s> {
        fn new(sources: &'s mut SourceMap) -> Self {
            let module_sources = ModuleSources::new(PathBuf::new(), PathBuf::new());
            Self {
                expander: Expander::new(sources, module_sources, &FixtureRuntime),
            }
        }

        fn load(&mut self, path: &str) -> ModuleId {
            let source = self.expander.sources.add(path, "");
            self.expander
                .load_source_module(ModulePath::new(path), &[source])
        }

        fn holds(&self, module: ModuleId) -> bool {
            let tables = &self.expander.tables;
            tables.expanded.contains_key(&module) || tables.order.contains(&module)
        }
    }

    #[test]
    fn only_the_modules_of_the_trial_lose_their_expansion() {
        let mut sources = SourceMap::default();
        let mut fixture = TrialFixture::new(&mut sources);
        let kept = fixture.load("geometry");
        let before = ModulesBeforeTrial::of(&fixture.expander);
        let undone = fixture.load("shapes");
        before.restore(&mut fixture.expander);
        assert!(fixture.holds(kept));
        assert!(!fixture.holds(undone));
    }
}
