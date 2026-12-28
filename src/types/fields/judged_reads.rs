use std::rc::Rc;

use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::source::Span;

pub(in crate::types) type ReadInMember = (BindingId, Span);

#[derive(Clone, Debug)]
pub(in crate::types) enum JudgedReads {
    Every,
    Each(Rc<FxHashSet<ReadInMember>>),
}

impl Default for JudgedReads {
    fn default() -> Self {
        Self::Each(Rc::default())
    }
}

impl JudgedReads {
    pub(in crate::types) fn add(&mut self, read: Option<ReadInMember>) {
        if let Self::Each(reads) = self {
            Rc::make_mut(reads).extend(read);
        }
    }

    pub(in crate::types) fn contain(&self, read: ReadInMember) -> bool {
        match self {
            Self::Every => true,
            Self::Each(reads) => reads.contains(&read),
        }
    }
}
