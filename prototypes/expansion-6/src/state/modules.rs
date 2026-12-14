mod module_registry;
mod source_map;

pub use module_registry::ModuleRegistry;
pub use source_map::SourceMap;

pub struct ModuleGraph<'s> {
    pub sources: &'s mut SourceMap,
    pub registry: ModuleRegistry,
}

impl<'s> ModuleGraph<'s> {
    pub fn new(sources: &'s mut SourceMap) -> Self {
        Self {
            sources,
            registry: ModuleRegistry::default(),
        }
    }
}
