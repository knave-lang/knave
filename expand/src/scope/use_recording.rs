pub(super) mod use_log;

use std::rc::Rc;

use super::name_entry::NameEntry;
use use_log::{LoggedUse, UseLog};

#[derive(Clone, Default)]
pub(super) enum TableUses {
    #[default]
    Recorded,
    Logged(Rc<UseLog>),
    Ignored,
}

impl TableUses {
    #[inline(always)]
    pub(super) fn recording(&self) -> UseRecording<'_> {
        match self {
            Self::Recorded => UseRecording::Recorded,
            Self::Logged(log) => UseRecording::Logged(log),
            Self::Ignored => UseRecording::Ignored,
        }
    }
}

#[derive(Clone, Copy, Default)]
pub enum UseRecording<'t> {
    #[default]
    Recorded,
    Logged(&'t UseLog),
    Ignored,
}

impl UseRecording<'_> {
    pub(super) fn record(self, entry: &NameEntry) {
        match self {
            Self::Recorded => entry.use_mark().mark(),
            Self::Logged(log) => {
                entry.use_mark().mark();
                log.note(LoggedUse {
                    binding: entry.binding(),
                    bound_in: entry.scopes().clone(),
                });
            }
            Self::Ignored => {}
        }
    }
}
