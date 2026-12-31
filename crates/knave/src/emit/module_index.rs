use std::cell::OnceCell;

use rustc_hash::FxHashMap;

use crate::core::ModuleId;
use crate::types::{TypedModule, TypedProgram};

pub struct ModuleIndex<'p> {
    program: &'p TypedProgram,
    positions: OnceCell<FxHashMap<ModuleId, usize>>,
}

impl<'p> ModuleIndex<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            positions: OnceCell::new(),
        }
    }

    pub fn module(&self, module: ModuleId) -> &'p TypedModule {
        let positions = self.positions.get_or_init(|| {
            (self.program.modules.iter().enumerate())
                .map(|(position, candidate)| (candidate.id, position))
                .collect()
        });
        let position = positions.get(&module).expect("module exists");
        &self.program.modules[*position]
    }
}

#[cfg(test)]
mod tests {
    use super::ModuleIndex;
    use crate::typed_fixtures::TypedSource;
    use crate::types::TypedProgram;

    struct ModuleIndexFixture {
        program: TypedProgram,
    }

    impl ModuleIndexFixture {
        const SOURCE: &str = "(defn main () (println \"hello\"))";

        fn new() -> Self {
            Self {
                program: TypedSource::expand(Self::SOURCE).typed(),
            }
        }
    }

    #[test]
    fn each_module_is_found_by_its_id() {
        let fixture = ModuleIndexFixture::new();
        let index = ModuleIndex::new(&fixture.program);
        for module in &fixture.program.modules {
            assert_eq!(index.module(module.id).path, module.path);
        }
    }
}
