use super::name_entry::NameEntry;
use super::use_recording::UseRecording;
use crate::core::BindingId;

pub struct QualifiedEntries<'t> {
    entries: Vec<&'t NameEntry>,
    uses: UseRecording,
}

impl<'t> QualifiedEntries<'t> {
    pub(super) fn new(entries: Vec<&'t NameEntry>, uses: UseRecording) -> Self {
        Self { entries, uses }
    }

    pub fn bindings(&self) -> Vec<BindingId> {
        self.entries.iter().map(|entry| entry.binding()).collect()
    }

    pub fn retain(&mut self, keep: impl Fn(BindingId) -> bool) {
        self.entries.retain(|entry| keep(entry.binding()));
    }

    pub fn mark_uses(&self) {
        self.entries
            .iter()
            .for_each(|entry| self.uses.record(entry.use_mark()));
    }
}
