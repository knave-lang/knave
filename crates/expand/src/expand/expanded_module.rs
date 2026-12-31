use std::path::PathBuf;

use super::{Expander, PreludeState, Program};
use crate::core::ModulePath;
use crate::expand::FixtureRuntime;
use crate::modules::ModuleSources;
use crate::source::SourceMap;

pub struct ExpandedModule;

impl ExpandedModule {
    pub const MODULE: &str = "fixture";

    pub fn of(text: &str) -> Program {
        Self::of_entry(Self::MODULE, text)
    }

    pub fn on_saved_prelude(text: &str) -> Program {
        Self::of_entry_on_saved_prelude(Self::MODULE, text)
    }

    pub fn of_entry(path: &str, text: &str) -> Program {
        Self::expanded_by(path, text, |sources, module_sources| {
            Expander::new(sources, module_sources, &FixtureRuntime)
        })
    }

    pub fn of_entry_on_saved_prelude(path: &str, text: &str) -> Program {
        Self::expanded_by(path, text, |sources, module_sources| {
            Expander::new(sources, module_sources, &FixtureRuntime)
                .with_prelude(Self::saved_prelude())
        })
    }

    pub fn saved_prelude() -> PreludeState {
        PreludeState::load(PreludeState::build(&FixtureRuntime).save().leak())
            .expect("the saved prelude loads")
    }

    pub fn module_sources() -> ModuleSources {
        ModuleSources::new(PathBuf::new(), PathBuf::new())
    }

    fn expanded_by(
        path: &str,
        text: &str,
        make: impl for<'s> FnOnce(&'s mut SourceMap, ModuleSources) -> Expander<'s>,
    ) -> Program {
        let mut sources = SourceMap::default();
        let entry = sources.add(path, text);
        make(&mut sources, Self::module_sources())
            .expand(ModulePath::new(path), entry)
            .unwrap_or_else(|_| panic!("the program expands"))
    }
}
