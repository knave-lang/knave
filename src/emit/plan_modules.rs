use std::cell::OnceCell;

use knave_expand::mangle::NameMangler;
use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::{ModuleId, ModulePath};
use crate::types::TypedProgram;

pub struct PlanModules<'p> {
    program: &'p TypedProgram,
    positions: OnceCell<FxHashMap<ModuleId, usize>>,
    emitted: FxHashSet<ModuleId>,
}

impl<'p> PlanModules<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            positions: OnceCell::new(),
            emitted: FxHashSet::default(),
        }
    }

    pub fn mark_emitted(&mut self, emitted: FxHashSet<ModuleId>) {
        self.emitted = emitted;
    }

    pub fn is_emitted(&self, module: ModuleId) -> bool {
        self.emitted.contains(&module)
    }

    pub fn segments(&self, module: ModuleId) -> Vec<String> {
        Self::segments_of(self.path(module))
    }

    pub fn segments_of(path: &ModulePath) -> Vec<String> {
        path.as_str()
            .split(ModulePath::SEPARATOR)
            .map(NameMangler::value)
            .collect()
    }

    fn path(&self, module: ModuleId) -> &'p ModulePath {
        let positions = self.positions.get_or_init(|| {
            (self.program.modules.iter().enumerate())
                .map(|(position, candidate)| (candidate.id, position))
                .collect()
        });
        let position = positions.get(&module).expect("module exists");
        &self.program.modules[*position].path
    }
}

#[cfg(test)]
mod tests {
    use super::PlanModules;
    use crate::core::ModulePath;
    use crate::types::{TypedProgram, TypedSource};

    struct PlanModulesFixture {
        program: TypedProgram,
    }

    impl PlanModulesFixture {
        const SOURCE: &str = "(defn main () (println \"hello\"))";

        fn new() -> Self {
            Self {
                program: TypedSource::expand(Self::SOURCE).typed(),
            }
        }

        fn segments_of_every_module(&self) -> Vec<(String, Vec<String>)> {
            let modules = PlanModules::new(&self.program);
            (self.program.modules.iter())
                .map(|module| {
                    let path = module.path.as_str().to_string();
                    (path, modules.segments(module.id))
                })
                .collect()
        }
    }

    #[test]
    fn each_module_takes_one_segment_per_part_of_its_path() {
        let fixture = PlanModulesFixture::new();
        for (path, segments) in fixture.segments_of_every_module() {
            assert_eq!(
                segments.len(),
                path.split(ModulePath::SEPARATOR).count(),
                "{path}"
            );
        }
    }

    #[test]
    fn a_module_is_emitted_once_marked() {
        let fixture = PlanModulesFixture::new();
        let mut modules = PlanModules::new(&fixture.program);
        let entry = fixture.program.entry;
        assert!(!modules.is_emitted(entry));
        modules.mark_emitted([entry].into_iter().collect());
        assert!(modules.is_emitted(entry));
    }
}
