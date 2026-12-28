use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::fields::PossiblyPrivateRead;
use super::settled_read::SettledRead;
use super::ty::{Type, TypeVar};
use crate::core::FieldLabel;
use crate::source::Span;

#[derive(Default)]
pub(super) struct OpenReadFacts {
    settled: Rc<FxHashMap<Span, SettledRead>>,
    opened: Vec<OpenedRead>,
    possibly_private: Vec<PossiblyPrivateRead>,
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

    pub(super) fn record_possibly_private(
        &mut self,
        reads: impl IntoIterator<Item = PossiblyPrivateRead>,
    ) {
        self.possibly_private.extend(reads);
    }

    pub(super) fn take_possibly_private(&mut self) -> Vec<PossiblyPrivateRead> {
        std::mem::take(&mut self.possibly_private)
    }

    pub(super) fn settled(&self, read: Span) -> Option<&SettledRead> {
        self.settled.get(&read)
    }
}
