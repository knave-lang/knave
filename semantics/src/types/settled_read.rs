mod pinned_struct;

use super::ty::Type;

pub(super) use pinned_struct::PinnedStruct;

#[derive(Clone, Debug)]
pub(super) enum SettledRead {
    Read(Type),
    Owner(PinnedStruct),
}
