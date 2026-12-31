use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::settled_read::SettledRead;
use crate::core::FieldLabel;
use crate::source::Span;
use crate::types::fields::{JudgedReads, PossiblyPrivateReads};
use crate::types::ty::{Type, TypeVar};

#[derive(Default)]
pub(in crate::types) struct OpenReadFacts {
    settled: Rc<FxHashMap<Span, SettledRead>>,
    opened: Vec<OpenedRead>,
    possibly_private: PossiblyPrivateReads,
}

pub(in crate::types) struct OpenedRead {
    pub(in crate::types) owner: TypeVar,
    pub(in crate::types) read: Type,
    pub(in crate::types) label: FieldLabel,
}

impl OpenReadFacts {
    pub(in crate::types) fn new(
        settled: Rc<FxHashMap<Span, SettledRead>>,
        judged: JudgedReads,
    ) -> Self {
        Self {
            settled,
            possibly_private: PossiblyPrivateReads::new(judged),
            ..Self::default()
        }
    }

    pub(in crate::types) fn open(&mut self, opened: OpenedRead) {
        self.opened.push(opened);
    }

    pub(in crate::types) fn opened_count(&self) -> usize {
        self.opened.len()
    }

    pub(in crate::types) fn take_opened(&mut self) -> Vec<OpenedRead> {
        std::mem::take(&mut self.opened)
    }

    pub(in crate::types) fn possibly_private(&self) -> &PossiblyPrivateReads {
        &self.possibly_private
    }

    pub(in crate::types) fn possibly_private_mut(&mut self) -> &mut PossiblyPrivateReads {
        &mut self.possibly_private
    }

    pub(in crate::types) fn settled(&self, read: Span) -> Option<&SettledRead> {
        self.settled.get(&read)
    }
}
