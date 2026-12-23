use std::ops::Range;
use std::rc::Rc;

use super::project_files::ProjectFiles;
use crate::core::{BindingArena, BindingId};
use crate::source::SourceId;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DefinitionKey {
    file: SourceId,
    range: Range<usize>,
    name: Rc<str>,
}

impl DefinitionKey {
    pub fn of(binding: BindingId, bindings: &BindingArena, files: &ProjectFiles) -> Option<Self> {
        let definition = bindings.get(binding);
        let span = definition.span()?;
        Some(Self {
            file: files.first_loaded(span.source()),
            range: span.range(),
            name: definition.name().into(),
        })
    }
}
