use crate::source::{SourceId, SourceMap};

pub(super) struct EntrySource;

impl EntrySource {
    const NAME: &str = "lone-prelude-module-entry";

    pub(super) fn add_to(sources: &mut SourceMap) -> SourceId {
        sources.add(Self::NAME, "")
    }
}
