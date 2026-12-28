use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::name_entries::NameEntries;
use super::name_indexes::NameIndexes;
use super::prelude_names::PreludeNames;
use super::use_recording::UseRecording;
use crate::core::Namespace;

#[derive(Clone, Copy)]
pub(super) struct TableNames<'t> {
    pub(super) entries: &'t FxHashMap<(Rc<str>, Namespace), NameEntries>,
    pub(super) prelude: &'t PreludeNames,
    pub(super) indexes: &'t NameIndexes,
    pub(super) uses: UseRecording<'t>,
}
