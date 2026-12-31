mod pinned_struct;

use crate::types::ty::Type;

pub(in crate::types) use pinned_struct::PinnedStruct;

#[derive(Clone, Debug)]
pub(in crate::types) enum SettledRead {
    Read(Type),
    Owner(PinnedStruct),
}
