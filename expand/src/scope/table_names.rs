use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::name_entries::NameEntries;
use super::prelude_names::PreludeNames;
use super::qualified_names::QualifiedNames;
use super::use_recording::UseRecording;
use crate::core::Namespace;

pub(super) struct TableNames<'t> {
    pub(super) entries: &'t FxHashMap<(Rc<str>, Namespace), NameEntries>,
    pub(super) prelude: &'t PreludeNames,
    pub(super) qualified_names: &'t QualifiedNames,
    pub(super) uses: UseRecording,
}
