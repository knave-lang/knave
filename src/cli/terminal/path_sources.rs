use std::io;
use std::path::Path;

use crate::modules::ModuleSources;
use crate::source::{SourceId, SourceMap, SourceName};

pub struct PathSources<'a> {
    sources: &'a mut SourceMap,
}

impl<'a> PathSources<'a> {
    pub fn new(sources: &'a mut SourceMap) -> Self {
        Self { sources }
    }

    pub fn load_file(&mut self, path: &Path) -> io::Result<SourceId> {
        let text = ModuleSources::read_file(path)?;
        let name = SourceName::of_file(path.display().to_string());
        Ok(self.sources.add(name, text))
    }

    pub fn add_folder(&mut self, name: impl Into<String>) -> SourceId {
        self.sources.add_folder(name)
    }
}
