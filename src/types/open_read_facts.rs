use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::fields::GuardedRead;
use super::settled_read::SettledRead;
use super::ty::{Type, TypeVar};
use crate::core::FieldLabel;
use crate::source::Span;

#[derive(Default)]
pub(super) struct OpenReadFacts {
    settled: Rc<FxHashMap<Span, SettledRead>>,
    opened: Vec<OpenedRead>,
    guarded: Vec<GuardedRead>,
}

pub(super) struct OpenedRead {
    pub(super) owner: TypeVar,
    pub(super) read: Type,
    pub(super) label: FieldLabel,
}

impl OpenReadFacts {
    pub(super) fn new(settled: Rc<FxHashMap<Span, SettledRead>>) -> Self {
        Self {
            settled,
            ..Self::default()
        }
    }

    pub(super) fn open(&mut self, opened: OpenedRead) {
        self.opened.push(opened);
    }

    pub(super) fn opened_count(&self) -> usize {
        self.opened.len()
    }

    pub(super) fn take_opened(&mut self) -> Vec<OpenedRead> {
        std::mem::take(&mut self.opened)
    }

    pub(super) fn guard(&mut self, reads: impl IntoIterator<Item = GuardedRead>) {
        self.guarded.extend(reads);
    }

    pub(super) fn take_guarded(&mut self) -> Vec<GuardedRead> {
        std::mem::take(&mut self.guarded)
    }

    pub(super) fn settled(&self, read: Span) -> Option<&SettledRead> {
        self.settled.get(&read)
    }
}
