use rustc_hash::FxHashSet;

use super::emitted_module::EmittedModule;
use super::module_index::ModuleIndex;
use super::module_name::ModuleName;
use crate::core::{BindingId, ModuleId, ModulePath};
use crate::emit::plan::item_info::ItemInfo;
use crate::types::TypedProgram;

pub struct CratePaths<'p> {
    program: &'p TypedProgram,
    module_index: ModuleIndex<'p>,
}

impl<'p> CratePaths<'p> {
    const CRATE_ROOT: &'static str = "crate";

    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            module_index: ModuleIndex::new(program),
        }
    }

    pub fn modules(&self, walked: &FxHashSet<ModuleId>) -> Vec<EmittedModule> {
        (self.program.modules.iter())
            .filter(|module| walked.contains(&module.id))
            .map(|module| EmittedModule {
                id: module.id,
                segments: Self::segments_of(&module.path),
            })
            .collect()
    }

    pub fn to_item(&self, item: &ItemInfo, from: ModuleId) -> String {
        if item.module == from {
            item.name.clone()
        } else {
            self.rooted_path(item.module, &item.name)
        }
    }

    pub fn to_trait(&self, binding: BindingId, from: ModuleId) -> String {
        let traits = self.program.declarations.traits();
        if let Some(path) = traits.rust_paths().written(binding) {
            return path.to_string();
        }
        let definition = (traits.definitions().iter())
            .find(|definition| definition.binding == binding)
            .expect("a trait method names a trait definition");
        if definition.module == from {
            definition.rust_name.to_string()
        } else {
            self.rooted_path(definition.module, &definition.rust_name)
        }
    }

    fn rooted_path(&self, module: ModuleId, name: &str) -> String {
        let mut segments = vec![Self::CRATE_ROOT.to_string()];
        if module != self.program.entry {
            segments.extend(Self::segments_of(&self.module_index.module(module).path));
        }
        segments.push(name.to_string());
        segments.join("::")
    }

    fn segments_of(path: &ModulePath) -> Vec<String> {
        path.as_str()
            .split(ModulePath::SEPARATOR)
            .map(ModuleName::of)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::CratePaths;
    use crate::core::ModuleId;
    use crate::emit::plan::item_info::ItemInfo;
    use crate::emit::plan::item_kind::ItemKind;
    use crate::emit::visibility::Visibility;
    use crate::types::{TypedModule, TypedProgram, TypedSource};

    struct CratePathsFixture {
        program: TypedProgram,
    }

    impl CratePathsFixture {
        fn new() -> Self {
            Self {
                program: TypedSource::expand("(defn main () (println \"hello\"))").typed(),
            }
        }

        fn prelude_module(&self) -> &TypedModule {
            (self.program.modules.iter())
                .find(|module| module.path.as_str().starts_with("prelude/"))
                .expect("the program holds a module of the prelude")
        }

        fn path_to_area(&self, module: ModuleId, from: ModuleId) -> String {
            let area = ItemInfo {
                module,
                name: "area".to_string(),
                kind: ItemKind::Function,
                visibility: Visibility::Private,
            };
            CratePaths::new(&self.program).to_item(&area, from)
        }
    }

    #[test]
    fn an_item_of_the_same_module_goes_by_its_name() {
        let fixture = CratePathsFixture::new();
        let module = fixture.prelude_module().id;
        assert_eq!(fixture.path_to_area(module, module), "area");
    }

    #[test]
    fn an_item_of_the_entry_module_sits_at_the_crate_root() {
        let fixture = CratePathsFixture::new();
        let path = fixture.path_to_area(fixture.program.entry, fixture.prelude_module().id);
        assert_eq!(path, "crate::area");
    }

    #[test]
    fn an_item_of_another_module_goes_by_the_path_of_its_module() {
        let fixture = CratePathsFixture::new();
        let module = fixture.prelude_module();
        let path = fixture.path_to_area(module.id, fixture.program.entry);
        assert!(path.starts_with("crate::prelude::"), "{path}");
        assert!(path.ends_with("::area"), "{path}");
    }
}
