use rustc_hash::FxHashSet;

use super::scope_ending::DroppedStorage;
use crate::core::BindingId;

#[derive(Default)]
pub struct OpenScope<'w> {
    pub homes: StorageHomes,
    pub lent: FxHashSet<BindingId>,
    pub dropped: DroppedStorage<'w>,
    pub kind: ScopeKind,
}

#[derive(Clone, Copy)]
pub struct StorageHomes {
    pub locals: usize,
    pub temporaries: usize,
    pub owners: Option<usize>,
    pub kept: usize,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum ScopeKind {
    #[default]
    Plain,
    Joined,
    Turns,
}

impl<'w> OpenScope<'w> {
    pub fn innermost<'s>(open: &'s [Self]) -> &'s Self {
        open.last().expect("the root scope stays open")
    }
}

impl StorageHomes {
    const ROOT: usize = 0;

    pub fn all_in(scope: usize) -> Self {
        Self {
            locals: scope,
            temporaries: scope,
            owners: Some(scope),
            kept: scope,
        }
    }
}

impl Default for StorageHomes {
    fn default() -> Self {
        Self::all_in(Self::ROOT)
    }
}
